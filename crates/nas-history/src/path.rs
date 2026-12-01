//! Canonicalização tolerante a um caminho que ainda não existe —
//! `Path::canonicalize` normal (segue `..` e links simbólicos), mas
//! sem falhar quando o próprio caminho (ou um sufixo dele) não existe
//! ainda no disco: resolve a partir do primeiro ancestral existente e
//! junta o resto por cima. Usada por toda chave de histórico que
//! precisa bater entre processos diferentes — `nas hook` e `nas-term`
//! (docs/decisions/0009-integracao-por-observacao.md §5) — mesmo que
//! um deles tenha aberto o arquivo por um caminho relativo ou por um
//! link simbólico.

use std::io;
use std::path::{Path, PathBuf};

pub fn canonicalize_lenient(path: &Path) -> io::Result<PathBuf> {
    if let Ok(canonical) = path.canonicalize() {
        return Ok(canonical);
    }
    let mut remainder = Vec::new();
    let mut ancestor = path.to_path_buf();
    loop {
        let file_name = ancestor
            .file_name()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "caminho inválido"))?
            .to_owned();
        remainder.push(file_name);
        let Some(parent) = ancestor.parent().map(Path::to_path_buf) else {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "nenhum ancestral existente",
            ));
        };
        if let Ok(canonical_parent) = parent.canonicalize() {
            let mut result = canonical_parent;
            for part in remainder.into_iter().rev() {
                result.push(part);
            }
            return Ok(result);
        }
        ancestor = parent;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caminho_existente_resolve_links_simbolicos() {
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("real");
        std::fs::create_dir(&real).unwrap();
        std::fs::write(real.join("a.txt"), "x").unwrap();
        let link = dir.path().join("link");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&real, &link).unwrap();

        #[cfg(unix)]
        assert_eq!(
            canonicalize_lenient(&link.join("a.txt")).unwrap(),
            real.canonicalize().unwrap().join("a.txt")
        );
    }

    #[test]
    fn caminho_inexistente_resolve_a_partir_do_ancestral_que_existe() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("sub").join("novo.txt");
        // "sub" ainda não existe — só `dir` existe de verdade.
        let resolved = canonicalize_lenient(&target).unwrap();
        assert_eq!(
            resolved,
            dir.path().canonicalize().unwrap().join("sub/novo.txt")
        );
    }
}
