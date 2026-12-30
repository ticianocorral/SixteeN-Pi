//! O que o jogador guarda de cada jogo além da bateria do cartucho: 4 estados em
//! `states/<jogo>/` e 8 screenshots em `screenshots/<jogo>/`. Tudo na pasta
//! da rede, um arquivo por espaço, com um `.txt` ao lado que diz quando foi.

use std::io;
use std::path::{Path, PathBuf};

use crate::fsutil::write_atomic;

pub const STATES: usize = 4;
pub const SHOTS: usize = 8;

/// Os espaços de um jogo numa das pastas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slots {
    dir: PathBuf,
    count: usize,
    /// A extensão do arquivo que faz o espaço existir.
    ext: &'static str,
}

fn stem(game: &Path) -> &str {
    game.file_stem().and_then(|s| s.to_str()).unwrap_or("jogo")
}

impl Slots {
    pub fn states(root: &Path, game: &Path) -> Slots {
        Slots { dir: root.join(stem(game)), count: STATES, ext: "state" }
    }

    pub fn shots(root: &Path, game: &Path) -> Slots {
        Slots { dir: root.join(stem(game)), count: SHOTS, ext: "jpg" }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn file(&self, i: usize, ext: &str) -> PathBuf {
        self.dir.join(format!("{}.{ext}", i + 1))
    }

    /// A imagem do espaço `i` (do estado, a miniatura do momento).
    pub fn image(&self, i: usize) -> PathBuf {
        self.file(i, "jpg")
    }

    /// Quando cada espaço foi gravado; `None` = vazio. Um arquivo copiado de
    /// fora, sem o `.txt`, aparece sem data.
    pub fn list(&self) -> Vec<Option<String>> {
        (0..self.count)
            .map(|i| {
                self.file(i, self.ext).is_file().then(|| {
                    let label = std::fs::read_to_string(self.file(i, "txt")).unwrap_or_default();
                    let label = label.trim();
                    if label.is_empty() { "sem data".to_string() } else { label.to_string() }
                })
            })
            .collect()
    }

    /// Grava o espaço `i`. A imagem e a data vão antes: se a energia cair no
    /// meio, o espaço antigo continua valendo.
    pub fn write(&self, i: usize, label: &str, image: &[u8], state: Option<&[u8]>) -> io::Result<()> {
        if i >= self.count {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        std::fs::create_dir_all(&self.dir)?;
        write_atomic(self.file(i, "txt"), label)?;
        write_atomic(self.image(i), image)?;
        match state {
            Some(s) => write_atomic(self.file(i, "state"), s),
            None => Ok(()),
        }
    }

    pub fn read_state(&self, i: usize) -> io::Result<Vec<u8>> {
        std::fs::read(self.file(i, "state"))
    }

    pub fn erase(&self, i: usize) -> io::Result<()> {
        std::fs::remove_file(self.file(i, self.ext))?;
        for ext in ["jpg", "txt"] {
            let _ = std::fs::remove_file(self.file(i, ext));
        }
        // Só sai se ficou vazia.
        let _ = std::fs::remove_dir(&self.dir);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_states_and_eight_shots_per_game() {
        let root = std::env::temp_dir().join(format!("retroplay-slots-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let game = Path::new("/r/Super Metroid (USA).sixt");
        let s = Slots::states(&root.join("states"), game);
        assert_eq!(s.list(), vec![None; 4]);
        s.write(1, "29 dez · 22:41", b"img", Some(b"estado")).unwrap();
        s.write(1, "29 dez · 22:50", b"img2", Some(b"novo")).unwrap();
        assert_eq!(s.list()[1].as_deref(), Some("29 dez · 22:50"));
        assert_eq!(s.read_state(1).unwrap(), b"novo");
        assert_eq!(s.image(1), root.join("states/Super Metroid (USA)/2.jpg"));
        assert!(s.write(4, "", b"", Some(b"")).is_err());
        s.erase(1).unwrap();
        assert!(!s.dir().exists());

        let p = Slots::shots(&root.join("screenshots"), game);
        p.write(7, "", b"img", None).unwrap();
        assert_eq!(p.list().len(), 8);
        assert_eq!(p.list()[7].as_deref(), Some("sem data"));
        let _ = std::fs::remove_dir_all(&root);
    }
}
