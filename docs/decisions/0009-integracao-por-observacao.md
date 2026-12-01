# 0009 — integração por observação

## Status

Proposta — aguardando aprovação. Nada implementado; nenhum PR de
código abre a partir desta ADR até ela ser aceita.

## Contexto

A ADR 0006 §7 fixou, antes de rodar qualquer coisa, dois critérios
de decisão pro teste comparativo (`docs/benchmark-fase3.md`): o
cenário B (nas obrigatório) precisava de taxa de sucesso igual ou
maior que o cenário A (Claude Code normal) **e** no máximo 25% a
mais de tokens no total; o cenário C (nas oferecido, não obrigado)
tinha o mesmo critério de sucesso, com uma barra mais apertada de
tokens — no máximo 10% a mais.

**A bateria que decide (`docs/benchmark-fase3.md` §12, 45 rodadas,
rodada em 2026-11-30) não passou em nenhum dos dois:**

- **B × A: +64,7%** de tokens no total (B = 17 921 985, A =
  10 882 492) — bem acima do limite de 25%.
- **C × A: +21,9%** de tokens no total (C = 13 263 431, A =
  10 882 492) — acima do limite de 10%, mesmo sendo a configuração
  "sem obrigar nada".
- **Sucesso equivalente nos três cenários**: as tarefas 01-04
  (verificação mecânica, `cargo test --workspace`) deram 15/15 nos
  três. Na tarefa 05 (explicar, avaliação às cegas), B e C deram
  15/15 "pelo menos 4 de 5"; A deu 14/15 — uma única rodada (05/A/1)
  ficou em 3,5, dentro da variância normal de uma amostra de três por
  célula, não um padrão. Os dois cenários atendem a parte de
  **sucesso** do próprio critério (igual ou maior que A); nenhum
  atende a parte de **tokens**.
- **Zero uso das ferramentas do nas no cenário C, em quatro baterias
  seguidas** (ensaio, reduzida, a histórica do §9 e esta, com e sem
  `ToolSearch`): com as duas opções disponíveis — ferramentas nativas
  do Claude Code e `mcp__nas__*` via MCP —, o modelo nunca escolheu o
  nas-mcp nenhuma vez, em nenhuma das quinze rodadas de C de nenhuma
  bateria.

**Por que a bateria anterior (§9) saiu da decisão.** Entre as duas
baterias completas de 45 rodadas, a primeira (§9, histórica) rodou
com `ENABLE_TOOL_SEARCH=false` nos cenários B/C — e mediu B×A +48,2%,
C×A +45,3%. Uma checagem de validade pedida antes da decisão (§11)
mostrou que essa variável desligava a descoberta sob demanda
(`ToolSearch`) **pro Claude Code inteiro, não só pro nas**: ~89% do
imposto de tokens que ela parecia atribuir ao nas-mcp era, na
verdade, ferramentas próprias do Claude Code (`CronCreate`,
`Monitor`, `WebFetch`, ...) carregadas por tabela, sem nenhuma
relação com `mcp__nas__*` — o custo de verdade das doze ferramentas
do nas-mcp fica entre 1,8 e 1,9 mil tokens por turno, não os ~17,9
mil observados. A variável foi removida de `bench/rodar.sh`, e a
bateria do §9 ficou registrada como histórico, fora da decisão; a
do §12, sem essa variável, nos três cenários em configuração padrão
do Claude Code, é a que decide — e **mesmo com a diferença caindo
à metade em C (+45,3% → +21,9%)**, nenhum critério passa.

**Conclusão objetiva, lida com a hipótese do §7**: a hipótese era que
o ganho em controle/reversibilidade do nas (checkpoint automático de
sessão, diff e desfazer por autor) valeria a pena mesmo sem vencer em
eficiência de forma relevante — "relevante" foi definido antes de
rodar, pelos dois critérios acima. Nenhum dos dois passou. O próprio
§7 já previa o desfecho pra este caso: "o nas deixa de perseguir ser
um editor de propósito geral competitivo em eficiência de edição, e
passa a focar em histórico e supervisão sobre o que a IA já faz
direto, em vez de MCP de edição." Esta ADR é esse pivô.

## Decisão

### 1. O nas não é o caminho obrigatório de edição da IA

Nenhum agente é forçado a editar através do `nas-mcp` pra que o nas
tenha valor. O cenário C mostrou que, mesmo **tendo** a opção, um
agente competente não a escolhe por conta própria quando já tem
`Read`/`Edit`/`Write` nativas — e ainda assim paga um custo fixo só
por ela estar disponível (ADR 0006 §7-§8, 3f-prep documenta a mesma
causa: a lista de ferramentas do nas-mcp entra no esquema de toda
chamada, usada ou não). Insistir nesse caminho como obrigatório (o
antigo cenário B) é pior ainda: sem `Read`/`Edit`/`Write` pra
recorrer, o agente precisa descobrir o esquema do nas-mcp sob
demanda (18 chamadas de `ToolSearch` em 15 rodadas) e às vezes
contorna pelo shell quando acha mais incômodo (10 edições via shell
em B, contra 0-1 em A/C) — o oposto do controle que o nas deveria
oferecer.

### 2. A integração principal passa a ser por observação

Em vez de mediar toda edição da IA, o nas passa a **observar** o que
o agente já faz com as próprias ferramentas: ele registra autoria,
cria o checkpoint de sessão e alimenta a tela de revisão (ADR 0008,
já implementada) do mesmo jeito que faria se a edição tivesse vindo
do `nas-mcp` — só que sem exigir que o agente troque de ferramenta
pra isso. O valor que o benchmark não conseguiu medir a favor do nas
(controle, reversibilidade, revisão por trecho) continua disponível;
o custo que o benchmark mediu contra ele (esquema extra em toda
chamada, descoberta sob demanda, edição mais cara por chamada) some,
porque o agente nunca precisa tocar o `nas-mcp` pra ganhar isso.

### 3. `nas-mcp` continua existindo, como capacidade opcional

Não é removido — o cenário C (oferecer sem obrigar) continua
disponível pra quem quiser ligar, e as ferramentas de leitura
estruturada por símbolo (`list_symbols`/`read_symbol`, Tree-sitter,
3f-prep) continuam tendo valor próprio, independente de edição. O
que muda é a posição dele no produto: **desligado por padrão**, não
o caminho recomendado nem o que esta ADR investe em melhorar a
seguir — ver a reavaliação de 3b/3h na ADR 0006 §8 (atualizada por
esta ADR, abaixo).

### 4. Observação via hooks, para o Claude Code primeiro

**Regra central: hooks dizem *quem* fez a mudança; o conteúdo do
disco continua sendo a verdade sobre *o que* mudou.** Isso é a mesma
régua que a detecção de mudança externa já usa (ADR 0005 §1) — esta
ADR não troca essa régua, só dá ao nas uma segunda fonte de autoria
além de "foi editado pelo `nas-mcp`" ou "é externo". **Sem hook
instalado, ou sem configuração, nada muda**: a mudança continua
caindo em `Author::External`, exatamente como hoje.

Os [hooks do Claude Code](https://docs.claude.com/en/docs/claude-code/hooks)
disparam um comando externo em pontos nomeados da sessão, passando
um JSON pelo stdin e configurados em `.claude/settings.json` (ou
`settings.local.json`/`~/.claude/settings.json`, fora do projeto) sob
uma chave `hooks` por nome de evento, cada entrada com um `matcher`
(ex. nome da ferramenta) e um `command`. Dois eventos bastam pro
desenho abaixo — confirmados contra a documentação oficial antes de
escrever esta ADR:

- **`SessionStart`** — dispara no início (ou retomada) de uma
  sessão; o JSON no stdin inclui, entre os campos comuns a todo
  hook, `session_id` e `cwd`.
- **`PostToolUse`** — dispara depois de uma chamada de ferramenta
  bem-sucedida; pode ser filtrado por `matcher` pro nome da
  ferramenta (`Edit`, `Write`, `MultiEdit`, `NotebookEdit`); o JSON
  inclui `session_id`, `tool_name` e, pra essas quatro ferramentas,
  `tool_input.file_path` identificando o arquivo tocado.

(O esquema completo de `tool_input`/`tool_response` não está
documentado em detalhe por ferramenta — `file_path` é o único campo
de que este desenho depende, e esse está confirmado.)

**Um comando novo, sem daemon.** `nas hook <evento>` lê o JSON do
stdin e grava no histórico do projeto (`~/.local/state/nas/history/
<hash-do-projeto>/`, ADR 0005 §5), usando a mesma trava entre
processos que todo escritor do histórico já usa
(`nas_history::lock::HistoryLock`, flock em `.lock`) — o mesmo
mecanismo que já arbitra `nas-term` e `nas --mcp` escrevendo ao mesmo
tempo (revisão da etapa 3c). Não precisa de núcleo em segundo plano:
é um processo de vida curta, como `nas --mcp` hoje, que abre o
histórico, grava, e termina.

- **Início de sessão** (`nas hook session-start`): cria o checkpoint
  de sessão com `Author::Ai { agent: "claude-code", session }` (ADR
  0006 §6), onde `session` é o `session_id` do Claude Code.
  Diferente do `nas-mcp`, que cria esse checkpoint só na primeira
  chamada com efeito de verdade (criação lenta, pra não sobrar um
  checkpoint de uma sessão que nunca mudou nada) — aqui a criação é
  na hora, porque não existe um "primeiro comando" pra interceptar.
  Reaproveita a mesma idempotência que o `nas-mcp` já tem
  (`session_checkpoint_exists`, `nas-commands::registry`): se
  `SessionStart` disparar mais de uma vez pro mesmo `session_id`
  (retomada, por exemplo), não cria um segundo checkpoint. Um
  checkpoint automático de uma sessão que nunca edita nada é barato e
  cai na mesma poda que qualquer outro automático (ADR 0005 §5, os 20
  mais recentes por projeto) — não é um problema novo.
- **Depois de cada edição pelas ferramentas de arquivo** (`nas hook
  post-tool-use`, matando em `Edit|Write|MultiEdit|NotebookEdit`):
  lê o conteúdo atual do arquivo em `tool_input.file_path`, compara
  contra o último estado conhecido daquele arquivo nesta sessão (o
  checkpoint de sessão, na primeira edição; o próprio registro desta
  rotina, depois), grava a diferença no journal com `Author::Ai
  {agent: "claude-code", session}`, e chama
  `nas_history::record_last_save` com o hash do conteúdo novo e esse
  mesmo autor — **exatamente o mecanismo da issue #28**, hoje chamado
  de dentro de `nas --mcp` (`Workspace::record_last_save`,
  `nas-commands::context`), aqui chamado do lado de fora, a partir do
  hook. O efeito é o mesmo: um `nas-term` eventualmente aberto no
  mesmo arquivo confere `get_last_save` antes de journalar como
  `External` — bate o hash, já foi registrada por este hook, não
  duplica a autoria.

  **Ponto aberto pra implementação, não decidido aqui**: guardar só
  o *hash* da última gravação (o que a issue #28 já faz) basta pra
  evitar duplicar no `nas-term`, mas não basta pra calcular a
  diferença da *próxima* edição — pra isso, esta rotina precisa do
  *conteúdo* do último estado conhecido, não só do hash. A forma mais
  direta de resolver, sem inventar um formato de armazenamento novo,
  é guardar esse conteúdo no mesmo `objects/` endereçado por conteúdo
  que os checkpoints já usam (ADR 0005 §5) — dedup automático,
  nenhuma estrutura nova — referenciado a partir do registro de
  `last_save`. Fica para o PR que implementar esta etapa.
- **Edições pelo shell continuam sem hook** (nenhum evento do Claude
  Code dispara quando ele roda `sed`, `cat >`, ou qualquer edição via
  `Bash`) — continuam detectadas pelo disco como `Author::External`,
  igual a hoje. Como melhoria futura, e só como **inferência, nunca
  fato**: se um hook de `PostToolUse`/`SessionStart` tocou o mesmo
  projeto pouco antes de uma mudança externa ser detectada, o
  `nas-term` poderia anotar "provavelmente da sessão X" na barra de
  status — sem nunca gravar isso como `Author::Ai` no journal, que
  continua reservado pra autoria confirmada por um hook de verdade.
- **Permissão**: `nas hook` nunca escreve no arquivo do projeto — só
  lê o que a ferramenta do Claude Code já escreveu, e escreve no
  histórico do nas. Pela classificação de risco da ADR 0006 §5, isso
  é `WriteHistory`: roda direto, sem pedir aprovação, do mesmo jeito
  que `checkpoint_create` já faz hoje.
- **Instalação**: `nas hooks install` calcula o bloco que seria
  acrescentado a `.claude/settings.json` do projeto (os dois eventos
  acima, apontando pra `nas hook session-start`/`nas hook
  post-tool-use`, usando `${CLAUDE_PROJECT_DIR}` pra achar o
  binário), mostra o diff, e só grava com confirmação explícita.
  Nunca toca `.claude/settings.local.json` nem o `~/.claude/
  settings.json` do usuário sem ser essa a escolha explícita (fora de
  escopo decidir essa escolha agora — a primeira versão instala só no
  arquivo de projeto, versionável).
- **Outros agentes** (Cursor, outra integração do Claude Code via
  ACP, etc.): sem adaptador próprio, continuam só com a detecção por
  disco (`External`), igual a hoje. Um adaptador por agente é
  trabalho futuro, caso a caso — o protótipo de ACP (ADR 0006 §4,
  adiado, não cancelado) fica registrado como a próxima investigação
  nessa linha, não parte desta ADR.

## Fora de escopo desta ADR

- **Implementação de `nas hook`/`nas hooks install`** — esta ADR
  decide o desenho; o código é um PR (ou mais de um) depois dela ser
  aceita, como de costume.
- **Adaptador de observação para qualquer agente que não o Claude
  Code** — a lista de eventos e o formato do JSON são específicos
  dele; outro agente precisaria do próprio levantamento, do mesmo
  jeito que este documento fez para o Claude Code.
- **Daemon/núcleo em segundo plano (3b) e `elicitation` (3h)** — a
  ADR 0006 §8 é atualizada por esta ADR pra refletir que os dois
  perdem a urgência que tinham (ver lá), mas nenhuma decisão de
  removê-los ou cancelá-los é tomada aqui — ficam adiados, revisáveis
  se o uso do `nas-mcp` opcional crescer.
- **Desfazer seletivo por autor, numa sessão com edições de hook e de
  `nas-term` misturadas** — a mesma limitação que a ADR 0006 §6 já
  registra (restaurar o checkpoint de sessão desfaz o projeto
  inteiro, não só o que a sessão tocou) continua valendo aqui, sem
  mudança.
- **Retroagir a observação sobre sessões que já aconteceram antes do
  hook estar instalado** — o que já foi editado sem hook já está
  journalado como `External`; esta ADR não propõe reclassificar
  journal existente.

## Consequências

- `nas-mcp` deixa de ser a aposta principal da fase 3, mas não é
  trabalho perdido: as etapas 3a/3c/3d/3e e a revisão (ADR 0008) são
  reaproveitadas inteiras pela observação — é o mesmo histórico,
  mesma autoria, mesmo checkpoint de sessão, mesma tela de revisão,
  só alimentados por um gatilho diferente (hook, em vez de chamada
  MCP).
- `nas_history::record_last_save`/`get_last_save` (issue #28) passa a
  ter dois chamadores em vez de um (`nas --mcp` e `nas hook`) — nenhum
  dos dois precisa saber do outro; os dois já passam pelo mesmo
  `HistoryLock`.
- `docs/mcp.md` e a documentação de permissões continuam válidas como
  estão — descrevem uma capacidade que continua existindo, só que
  opcional; não precisam de correção por esta ADR.
- `CLAUDE.md` (a seção "O que é nas"/roteiro da fase 3) vai precisar
  de uma atualização refletindo que a fase 3 terminou no ponto de
  decisão e que a fase seguinte é "observação de agentes" — fica para
  o PR de implementação desta ADR, não para este PR de documentação
  (mesmo padrão que a própria ADR 0006 já usou para o `CLAUDE.md` da
  etapa 3a).
