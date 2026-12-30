//! A pasta de jogos vira a lista: `jogos/snes/<rom>`. Pastas de outros
//! consoles, de antes da 1.0.0, ficam no cartão e são ignoradas.

use std::path::{Path, PathBuf};

use crate::Console;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Game {
    /// Decide as pastas de save e de arte.
    pub console: Console,
    pub path: PathBuf,
    /// Nome mostrado na lista: o nome do arquivo sem a extensão e sem as
    /// tags do No-Intro entre parênteses ("Super Mario World (USA)" →
    /// "Super Mario World").
    pub title: String,
}

#[derive(Debug, Clone, Default)]
pub struct Library {
    /// Em ordem alfabética.
    pub games: Vec<Game>,
}

/// Lê `root/snes/`. Pasta que falta é só vazia.
pub fn scan(root: &Path) -> Library {
    let mut games = Vec::new();
    for console in Console::ALL {
        let Ok(entries) = std::fs::read_dir(root.join(console.dir_name())) else {
            continue;
        };
        games.extend(
            entries
                .filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.is_file())
                .filter(|p| p.extension().and_then(|e| e.to_str()).is_some_and(|e| console.accepts(e)))
                .filter(|p| !is_hidden(p))
                .map(|path| Game { console, title: display_title(&path), path }),
        );
    }
    let mut games = prefer_sixt(games);
    games.sort_by_key(|g| g.title.to_lowercase());
    Library { games }
}

/// O mesmo jogo em `.sixt` e solto (`Aladdin (USA).sixt` e
/// `Aladdin (USA).sfc`): fica só o `.sixt`, que traz a arte e o manual. O
/// arquivo solto não é apagado, e o save é o mesmo (vai pelo nome).
fn prefer_sixt(games: Vec<Game>) -> Vec<Game> {
    let stem = |g: &Game| g.path.file_stem().map(|s| s.to_os_string());
    let sixt: std::collections::HashSet<_> =
        games.iter().filter(|g| crate::sixt::is_sixt(&g.path)).filter_map(stem).collect();
    games
        .into_iter()
        .filter(|g| crate::sixt::is_sixt(&g.path) || stem(g).is_none_or(|s| !sixt.contains(&s)))
        .collect()
}

/// A mesma escolha para um jogo que chega de fora da lista (o cartão NFC
/// pode apontar para a ROM solta): o `.sixt` de mesmo nome ao lado, se há.
pub fn sixt_twin(path: PathBuf) -> PathBuf {
    if crate::sixt::is_sixt(&path) {
        return path;
    }
    let twin = path.with_extension("sixt");
    if twin.is_file() { twin } else { path }
}

fn is_hidden(p: &Path) -> bool {
    p.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.starts_with('.'))
}

pub fn display_title(path: &Path) -> String {
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    let cut = stem.find(" (").or_else(|| stem.find(" [")).unwrap_or(stem.len());
    let title = stem[..cut].trim();
    if title.is_empty() {
        stem.to_string()
    } else {
        title.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn tmpdir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("retroplay-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn titles_drop_no_intro_tags() {
        assert_eq!(display_title(Path::new("Super Mario World (USA).sfc")), "Super Mario World");
        assert_eq!(display_title(Path::new("Contra III [!].smc")), "Contra III");
        assert_eq!(display_title(Path::new("F-Zero.sfc")), "F-Zero");
    }

    #[test]
    fn scans_sorts_and_ignores_other_consoles() {
        let root = tmpdir("scan");
        for d in ["snes", "nes", "genesis", "gameboy"] {
            fs::create_dir_all(root.join(d)).unwrap();
        }
        fs::write(root.join("snes/Super Metroid (USA).sfc"), b"").unwrap();
        fs::write(root.join("snes/chrono trigger (USA).sfc"), b"").unwrap();
        fs::write(root.join("snes/Aladdin (USA).sixt"), b"").unwrap();
        fs::write(root.join("snes/Aladdin (USA).sfc"), b"").unwrap();
        fs::write(root.join("snes/leiame.txt"), b"").unwrap();
        fs::write(root.join("snes/._Super Metroid (USA).sfc"), b"").unwrap();
        // Dos Extras, que saíram na 1.0.0: ficam no cartão, fora da lista.
        fs::write(root.join("nes/Battletoads (USA).nes"), b"").unwrap();
        fs::write(root.join("gameboy/Tetris (World).gb"), b"").unwrap();
        fs::write(root.join("genesis/Sonic (USA).md"), b"").unwrap();

        let games = scan(&root).games;
        let titles: Vec<_> = games.iter().map(|g| g.title.as_str()).collect();
        assert_eq!(titles, ["Aladdin", "chrono trigger", "Super Metroid"]);
        assert!(crate::sixt::is_sixt(&games[0].path), "o .sixt ganha da ROM solta");
        // O cartão com a ROM solta abre o mesmo que a lista.
        assert_eq!(sixt_twin(root.join("snes/Aladdin (USA).sfc")), games[0].path);
        assert_eq!(sixt_twin(games[0].path.clone()), games[0].path);
        assert_eq!(sixt_twin(games[2].path.clone()), games[2].path);
        assert!(root.join("nes/Battletoads (USA).nes").is_file());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn missing_folder_is_an_empty_list() {
        let root = tmpdir("vazia");
        assert!(scan(&root).games.is_empty());
        let _ = fs::remove_dir_all(&root);
    }
}
