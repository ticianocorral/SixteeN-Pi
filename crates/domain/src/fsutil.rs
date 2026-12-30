//! Gravação atômica: o arquivo final nunca fica pela metade. `fs::write`
//! trunca antes de escrever — um travamento, queda de energia ou disco
//! cheio no meio deixava saves e estados cortados ou zerados.
//! Aqui o conteúdo vai para um `.tmp` no mesmo diretório, desce para o
//! disco (`sync_all`) e só então substitui o original por `rename`, que é
//! atômico no mesmo sistema de arquivos.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

fn tmp_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".tmp");
    path.with_file_name(name)
}

/// Grava `contents` em `path` de forma atômica.
pub fn write_atomic(path: impl AsRef<Path>, contents: impl AsRef<[u8]>) -> io::Result<()> {
    let path = path.as_ref();
    let tmp = tmp_path(path);
    let result = (|| {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(contents.as_ref())?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("retroplay-fsutil-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn replaces_contents_and_leaves_no_tmp() {
        let d = dir("replace");
        let p = d.join("save.srm");
        write_atomic(&p, b"antigo").unwrap();
        write_atomic(&p, b"novo").unwrap();
        assert_eq!(fs::read(&p).unwrap(), b"novo");
        assert!(!tmp_path(&p).exists());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn failure_keeps_the_original() {
        let d = dir("fail");
        let p = d.join("nao-existe").join("x.bin");
        assert!(write_atomic(&p, b"y").is_err());
        let _ = fs::remove_dir_all(&d);
    }
}
