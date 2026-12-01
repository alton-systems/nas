//! Registro pendente de "antes" de uma edição, pra casar
//! `pre-tool-use` com o `post-tool-use` correspondente pelo
//! `tool_use_id` — docs/decisions/0009-integracao-por-observacao.md
//! §5. Guarda o conteúdo em `objects/` (dedup automático, mesmo
//! armazenamento que os checkpoints já usam) e um pequeno registro em
//! `hook_pending/<hash-do-tool_use_id>.toml` apontando pro hash.
//!
//! `take_pending` consome o registro (lê e apaga): um `tool_use_id`
//! nunca casa duas vezes, e um `post-tool-use` que chega sem o `pre`
//! correspondente (ou depois de outro `post` já ter consumido o
//! mesmo id) encontra `None` — cai pra "desconhecida", o caminho
//! já descrito pela ADR pra qualquer par incompleto.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::checkpoint::store_object;

/// O que foi capturado no `pre-tool-use`: qual arquivo, e o hash do
/// conteúdo (em `objects/`) de antes da ferramenta rodar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingEdit {
    pub file: String,
    pub content_hash: String,
}

fn pending_dir(history_dir: &Path) -> PathBuf {
    history_dir.join("hook_pending")
}

/// Mesmo esquema de `crate::originals::entry_path`/`crate::last_save::entry_path`:
/// o nome do registro é um hash do `tool_use_id`, não o id em si.
fn entry_path(history_dir: &Path, tool_use_id: &str) -> PathBuf {
    let mut hasher = Sha256::new();
    hasher.update(tool_use_id.as_bytes());
    let key: String = hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    pending_dir(history_dir).join(format!("{key}.toml"))
}

/// Grava o conteúdo de antes e associa a este `tool_use_id` —
/// sobrescreve um pendente anterior do mesmo id, se houver (não
/// deveria acontecer em uso normal, mas sobrescrever é mais seguro
/// que acumular um registro órfão).
pub fn record_pending(
    history_dir: &Path,
    tool_use_id: &str,
    file: &str,
    content: &[u8],
) -> io::Result<()> {
    let _lock = crate::lock::HistoryLock::acquire(history_dir)?;
    fs::create_dir_all(pending_dir(history_dir))?;
    let content_hash = store_object(history_dir, content)?;
    let entry = PendingEdit {
        file: file.to_string(),
        content_hash,
    };
    let toml = toml::to_string_pretty(&entry)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
    crate::atomic::write_atomic(&entry_path(history_dir, tool_use_id), toml.as_bytes())
}

/// Lê e remove (consome) o registro pendente de `tool_use_id`, se
/// existir.
pub fn take_pending(history_dir: &Path, tool_use_id: &str) -> io::Result<Option<PendingEdit>> {
    let _lock = crate::lock::HistoryLock::acquire(history_dir)?;
    let path = entry_path(history_dir, tool_use_id);
    match fs::read_to_string(&path) {
        Ok(content) => {
            let entry: PendingEdit = toml::from_str(&content)
                .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
            fs::remove_file(&path)?;
            Ok(Some(entry))
        }
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(err),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grava_e_consome_uma_vez_so() {
        let dir = tempfile::tempdir().unwrap();
        record_pending(dir.path(), "tool-1", "a.txt", b"conteudo antigo").unwrap();

        let pending = take_pending(dir.path(), "tool-1")
            .unwrap()
            .expect("pendente");
        assert_eq!(pending.file, "a.txt");
        assert_eq!(
            crate::checkpoint::read_object(dir.path(), &pending.content_hash).unwrap(),
            b"conteudo antigo"
        );

        assert!(
            take_pending(dir.path(), "tool-1").unwrap().is_none(),
            "a segunda chamada não deveria encontrar nada — já foi consumido"
        );
    }

    #[test]
    fn tool_use_ids_diferentes_nao_se_misturam() {
        let dir = tempfile::tempdir().unwrap();
        record_pending(dir.path(), "tool-1", "a.txt", b"v1").unwrap();
        record_pending(dir.path(), "tool-2", "a.txt", b"v2").unwrap();

        let p1 = take_pending(dir.path(), "tool-1").unwrap().unwrap();
        let p2 = take_pending(dir.path(), "tool-2").unwrap().unwrap();
        assert_eq!(
            crate::checkpoint::read_object(dir.path(), &p1.content_hash).unwrap(),
            b"v1"
        );
        assert_eq!(
            crate::checkpoint::read_object(dir.path(), &p2.content_hash).unwrap(),
            b"v2"
        );
    }

    #[test]
    fn sem_nenhum_pendente_e_none() {
        let dir = tempfile::tempdir().unwrap();
        assert!(take_pending(dir.path(), "nunca-existiu").unwrap().is_none());
    }
}
