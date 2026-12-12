# 0015 — Windows (splits)

## Status

Proposed — awaiting approval. This PR's code already implements the
model, layout tree, navigation and screen described below (`docs/
keys.md` §5.7/§5.8/§6/§7 updated to match), but nothing here is final
until this ADR is accepted — this is the first time `Document` loses
its own cursor, a decision big enough to register properly (CLAUDE.md:
stop before an unrecorded big decision), even though the code to
implement it shipped alongside it rather than strictly before it.

## Context

`nas` has only ever shown one buffer at a time
(`App.active: usize` indexing `App.buffers: Vec<Buffer>`). `docs/
keys.md` §5.8 already reserved `Alt+j`/`;`/`k`/`l` for "go to the
window to the left/right/below/above", and §7 recorded why it wasn't
implemented yet: "`nas-term` doesn't have multiple panes". The review
mode ADR (0008), §6 "Out of scope", explicitly deferred showing the
review beside the edited code to this same dependency: "depends on
windows (ADR 0006 §8, out of phase 3, only after the decision)". This
step delivers that decision: split the screen into windows, each with
its own cursor/selection/scroll over a buffer, the way Emacs/Helix do.

## Decision

### 1. Data model

`nas_editor::Document` used to own `cursor: usize` and
`selection_anchor: Option<usize>` directly — every movement method
(`move_left`, `goto_line`, `region_for`, ...) read/wrote those fields
on `self`. That makes two windows on the same buffer impossible: they
need two independent cursors over the same text/history.

A grep across the workspace confirmed **no consumer outside
`nas-term`** uses `Document`'s cursor API — `nas-commands`/`nas-mcp`
only read content by path (`Workspace::document`/`full_text`), never
`cursor_offset`/`move_*`/`region_for`. The blast radius stays
contained to `nas-editor` (the public API) plus `nas-term` (its only
caller).

- A new `nas_editor::Cursor { position: usize, selection_anchor:
  Option<usize> }` (`Copy`, plain data, no logic). `Document` no
  longer has `cursor`/`selection_anchor` fields of its own.
- **Movement** methods (`move_left/right/up/down`, `move_to_line_*`,
  `goto_line`, `move_word_*`, `move_paragraph_*`) take `&mut Cursor`
  instead of mutating `self`: `Document` still computes the new
  position (it reads `self.rope`), it just no longer stores the
  result. This keeps helix-core isolated behind `nas-editor` (ADR
  0001) — nothing about that changes.
- **Editing** methods (`insert_char`, `delete_backward/forward`,
  `delete_region`, `delete_selection`, `replace_all`, `replace_region`)
  take `&mut Cursor`/`&Cursor` and update the cursor passed in exactly
  the way `Document` always has — editing in the window that
  performed the edit is **byte-for-byte identical** to before this
  change (the existing `nas-editor` test suite needed zero expectation
  changes).
- A new pure function, `Cursor::after_change(self, change:
  &TextChange) -> Cursor`, maps a position/anchor through a
  `TextChange` (`from`/`to`/`removed`/`inserted`, already existed,
  used before only to keep syntax highlighting in sync). `nas-term`
  uses this to fix up **every other window**'s cursor on the same
  buffer after an edit — the same problem `Document::pending_changes`
  already solves for incremental highlighting, reused rather than
  reinvented. The documented rule: a position before the edit is
  unaffected; a position at or after the edit's end shifts by
  `inserted.len() - removed.len()`; a position inside the edited
  range — including exactly at its start — collapses to the start of
  the edit. This is deliberately different from the editing window's
  own cursor, which for an insertion at its own position moves *after*
  what it just typed (the direct path above, not `after_change`) —
  that's what "typing" has always felt like.
- `nas-term::Buffer` drops `scroll`/`scroll_left` (now on `Window`,
  below); keeps `document`, `read_only`, `wrap_override` (stays per
  buffer, not per window — nothing in this feature asks for two
  windows on the same buffer wrapping differently, and it keeps things
  simpler), `highlighter`/`highlighted_source`/`highlighter_revision`
  (already independent of any one viewport — `Highlighter::
  highlights(range)` takes the visible range as a parameter on every
  call, no per-screen cache — so N windows on one buffer still cost
  one parse plus N cheap queries, not N parses). It also gains
  `last_cursor`/`last_scroll`/`last_scroll_left`, so a window that
  switches away from a buffer and back resumes exactly where it left
  off.
- A new `nas-term::Window { buffer: BufferId, cursor: nas_editor::
  Cursor, scroll: wrap::ScrollAnchor, scroll_left: usize }` — exactly
  what needs to be "per view" rather than "per document".
- `App` trades `buffers: Vec<Buffer>` + `active: usize` for `buffers:
  Vec<Buffer>` (still the deduplicated-by-path list of open documents)
  plus `windows: Windows` (a registry keyed by a monotonic, never
  recycled `WindowId` — avoids reference invalidation when a window
  closes) + `layout: WindowTree` + `active_window: WindowId`. `modal:
  Machine` stays global — one Insert/Visual/Sequential/Review state,
  not one per window: nothing in this feature asks for a per-window
  mode, and "which window is active" already decides who receives
  keystrokes.

### 2. Layout tree

Always binary — each split separates **one** window into two, the way
Emacs/Vim/Helix all do, never N-ary with a list of weights:

```rust
enum Axis { Horizontal, Vertical } // ratatui's own names (Layout::horizontal/vertical)
enum WindowTree {
    Leaf(WindowId),
    Split { axis: Axis, ratio: f32, first: Box<WindowTree>, second: Box<WindowTree> },
}
```

`ratio` is the first child's share of the split (0.0–1.0, clamped to
`[0.1, 0.9]` so a window never collapses to nothing). Equalizing walks
the *whole* tree and resets every node's `ratio` to 0.5 (not just the
active window's sibling — matches Vim's `Ctrl+w =`). Growing/shrinking
finds the split nearest the active window and adjusts its ratio by a
fixed step (5%), in whichever direction always grows/shrinks the
*active* window, regardless of which child it is.

Window-to-window navigation (`focus_in_direction`) is geometric, not
purely tree-based: it computes each window's actual on-screen `Rect`
(via `WindowTree::leaf_rects`, which lays the tree out with ratatui's
own `Layout::horizontal`/`vertical`) and picks the closest leaf
actually adjacent in the requested direction. A purely tree-based walk
("my parent's other child") gives the wrong answer on an irregular
layout — for example, an L-shape with one tall window on the left and
two stacked windows on the right: tree-adjacency would send "focus
left" from the bottom-right window to the top-right one (its sibling
in the tree), not to the actual window on its left.

### 3. Keys

Navigation (`Alt+j`/`;`/`k`/`l`) was already reserved and documented;
this step only implements it, without changing its meaning. A new
system prefix, `Ctrl+w` ("w"indow — free in `[system]` until now),
follows exactly the mechanism `Ctrl+t` ("tempo") already uses — not a
new mechanism, the same pattern applied to a new prefix:

| Key | Action | Why this letter |
|---|---|---|
| `Ctrl+w ;` | split beside (new window to the right, gets focus) | reuses the directional radical `;` = right, the same one `Alt+;` already uses for "go to the window on the right" — splitting in the direction you then navigate is the same idea, only the access key (Ctrl instead of Alt) changes |
| `Ctrl+w k` | split below (new window below, gets focus) | same idea with `k` = down, mirroring `Alt+k` |
| `Ctrl+w f` | close this window (the buffer stays open, Emacs-style) | free letter; distinct from `Ctrl+k` (close the *buffer*, pre-existing) — closing a window and closing a buffer are different actions and need different keys |
| `Ctrl+w s` | keep only this window | free, mnemonic ("só" = "only") |
| `Ctrl+w i` | equalize every window's size | free, mnemonic ("igualar" = "equalize") |
| `Ctrl+w a` | grow the active window | free, mnemonic ("aumentar" = "grow") |
| `Ctrl+w d` | shrink the active window | free, mnemonic ("diminuir" = "shrink"); doesn't collide with the global "delete" verb (`d` in `[visual]`) because each system prefix is its own closed table — the same already holds for `a` in `[system_prefixes.tempo]` ("autoria"), unrelated to `a` in `[objects.whole]` |

Every action gets a `[commands]` entry (name + description), so all
seven show up in the palette and the `/` command line for free — the
same mechanism any other command already uses (`docs/keys.md` §5.9),
no special-case dispatch code per command.

This does **not** resolve the open decision in `docs/keys.md` §10
about moving `Ctrl+b` to the alternate class — it already anticipated
this exact tension ("the directions are already window directions");
since `Ctrl+w` stays free and the directions stay window-navigation
only, that decision stays open and out of scope for this ADR.

### 4. Screen

`ui::draw`'s root layout generalizes from `[text_area, status_area,
echo_area]` to `[windows_area, echo_area]`: `windows_area` subdivides
recursively per `App.layout` (`WindowTree::leaf_rects`), each leaf
drawing its own gutter/content/status exactly as the single window
did before. The echo area stays global, one, at the very bottom — the
terminal's one real cursor (`place_cursor`) likewise stays on the
active window only.

No 4-sided border around each window (would cost 2 columns and 2 rows
per window). Like Vim/Helix/Emacs: a 1-column-wide vertical line
between side-by-side (`Horizontal`-split) windows; stacked
(`Vertical`-split) windows need no separator of their own, each one's
own status line already separates it from the one below. The active
window is told apart by its status line's *style* — reverse video,
same as today's single-window status line — while every other
window's status line is dimmed; a window's mode label (`[V]`/`[I]`/
...) only shows on the active one, since the modal state is global but
only meaningfully describes the window you're interacting with.

`ui::draw_content` checks the *window's own buffer* (`App::
buffer_read_only_for_window`) to decide whether to diff-render a
window's content, not the global modal state — checking `app.modal.
state() == Review` would wrongly diff-render every window the moment
any one of them had the review buffer open, since the modal state is
shared by all of them.

### 5. Integrations (summary — detail in PR 2)

- `Ctrl+t v` opens the review in a new window beside the code instead
  of swapping the active buffer; `g h` sends a hunk to the **sibling**
  window in the split, without closing the review.
- Live review updates (already shipped, PR #46) keep working with the
  review's window out of focus, preserving that window's own cursor
  position across a re-render.
- `Ctrl+o`/buffer switching act on `windows[active_window].buffer`,
  not a global index.
- Closing a buffer (`Ctrl+k`) shown in one or more windows: this PR
  already makes every window pointing at the closed buffer fall back
  to the most recently opened remaining buffer (or a fresh empty
  buffer, if none remain) — the index-shifting bookkeeping this needs
  stops being optional the moment more than one window can exist at
  all, not a PR 2 nicety. PR 2 is only the richer buffer-switching UX
  around it.
- Syntax highlighting and line wrap already respect each window's own
  width for free (both are pure functions of `(text, width)`,
  parametrized per call) — PR 2 only needs a visual confirmation test.

### 6. Performance

Nothing recomputes per window that wasn't already recomputed per
buffer before. `App::sync_highlighters` still iterates `buffers`, not
windows, and is still cheap when there are no `pending_changes`. Line
wrap (`wrap::wrap_line`) is a pure function of `(text, width)` with no
viewport cache — each window calls it with its own width, no extra
cost from there being more than one. Cursor fix-up after an edit
(§1) reuses the same `TextChange` queue already drained to keep
highlighting in sync — not a second pass over the document, just a
`for` loop over the (few) windows on that buffer.

## Architecture

```
crates/nas-term/src/window.rs   # WindowId, BufferId, Window, Axis, Direction, WindowTree, Windows
crates/nas-term/src/app.rs      # App.windows/layout/active_window, split/close/only/equalize/resize/focus
crates/nas-term/src/ui.rs       # per-window gutter/content/status, separators, active-window cursor placement
crates/nas-editor/src/document.rs  # Cursor, after_change, Cursor-taking movement/editing API
crates/nas-keys/keymap/default.toml  # [system] w, [system_prefixes.janela]
crates/nas-keys/src/machine.rs  # SystemAction::*Window*, Action::FocusWindow*, universal_action(Alt+direction)
```

## Out of scope for this ADR

- Everything in §5 beyond the index-shifting fix for closing a shown
  buffer — the review split, live-review-in-a-background-window, and
  `Ctrl+o`/buffer-switch acting on the active window are PR 2.
- Per-window modal state (Insert/Visual/... per window instead of
  global) — no concrete need for it yet.
- N-ary layouts, or any layout besides a binary split tree.
- Resolving `docs/keys.md` §10's open `Ctrl+b` question.

## Definition of done

- `cargo fmt && cargo clippy -- -D warnings && cargo test` green
  across the workspace.
- `nas-editor`: `Cursor`, `Cursor::after_change`, movement/editing
  methods taking a cursor — covered by unit tests, including the
  "cursor exactly at the edit point" case for a non-editing window.
- `nas-keys`: `Ctrl+w` prefix and `Alt+direction` as real actions
  (previously `universal_action` returned `None` for any Alt key) —
  covered by unit tests.
- `nas-term`: `Window`/`WindowTree`/`Windows`, split/close/only/
  equalize/resize/focus, per-window rendering — covered by unit tests
  (the tree itself), end-to-end tests through `App::handle_key`
  (window management, cross-window cursor mapping, buffer-close
  fallback), and `insta` snapshots for 2- and 3-window layouts.
- `docs/keys.md` §5.7 (new `Ctrl+w` table), §5.8 (`Alt+direction` no
  longer "reserved"), §6/§7 (window management no longer listed as
  not implemented) updated.

## Consequences

- `Document` no longer owns a cursor — every caller (today, only
  `nas-term`, plus two trivial AI-tool-surface call sites in
  `nas-commands` that never had a real cursor to begin with) must pass
  one in. This is the right trade for multiple independent views of
  one buffer, but it does make `nas-editor`'s API slightly more
  verbose for the single-cursor case it used to special-case for free.
- A window and a buffer are now different things with different
  lifetimes; code that used to think in terms of "the current buffer"
  has to be explicit about "the current *window*'s buffer" — the
  `_for_window` accessor pattern on `App` makes that explicit at every
  call site that cares.
- Screen rendering cost scales with the number of visible windows
  (gutter/content/status drawn once per leaf) rather than being
  constant — expected and bounded by how many windows actually fit on
  a terminal.
