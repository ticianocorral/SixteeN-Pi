//! A pasta de jogos vira a lista: `jogos/<console>/<rom>`. Console sem
//! nenhum jogo fica fora da tela de console.
//!
//! O SixteeN Pi é focado no SNES: o SNES tem a sua aba, e os jogos de todos
//! os outros cores (NES, PSX, Mega Drive, Game Boy) ficam juntos numa aba só,
//! **Extras**. Cada `Game` sabe de que console é.

use std::path::{Path, PathBuf};

use crate::Console;

/// Uma aba da tela de console: o console em foco ou os Extras.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tab {
    Console(Console),
    Extras,
}

impl Tab {
    /// O console que tem aba própria; todos os outros vão para os Extras.
    pub const MAIN: Console = Console::Snes;

    /// A aba onde os jogos de `c` aparecem.
    pub fn of(c: Console) -> Tab {
        if c == Tab::MAIN {
            Tab::Console(c)
        } else {
            Tab::Extras
        }
    }

    /// Nome para arquivos de arte (`consoles/<nome>.png`, `<nome>_logo.png`).
    pub fn dir_name(self) -> &'static str {
        match self {
            Tab::Console(c) => c.dir_name(),
            Tab::Extras => "extras",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Tab::Console(c) => c.label(),
            Tab::Extras => "EXTRAS",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Game {
    /// De que console (core) é este jogo.
    pub console: Console,
    pub path: PathBuf,
    /// Nome mostrado na lista: o nome do arquivo sem a extensão e sem as
    /// tags do No-Intro entre parênteses ("Super Mario World (USA)" →
    /// "Super Mario World").
    pub title: String,
}

#[derive(Debug, Clone, Default)]
pub struct Library {
    /// Só abas com pelo menos um jogo: o SNES primeiro, os Extras depois.
    pub consoles: Vec<(Tab, Vec<Game>)>,
}

impl Library {
    pub fn total(&self) -> usize {
        self.consoles.iter().map(|(_, g)| g.len()).sum()
    }

    /// Todos os jogos de `console`, em qualquer aba.
    pub fn games_of(&self, console: Console) -> Vec<&Game> {
        self.consoles.iter().flat_map(|(_, g)| g).filter(|g| g.console == console).collect()
    }
}

/// Lê `root/<console>/` para cada console. Pasta que falta é só vazia.
pub fn scan(root: &Path) -> Library {
    let mut main = Vec::new();
    let mut extras = Vec::new();
    for console in Console::ALL {
        let dir = root.join(console.dir_name());
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut games: Vec<Game> = entries
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.is_file())
            .filter(|p| {
                p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| console.accepts(e))
            })
            .filter(|p| !is_hidden(p))
            .map(|path| Game {
                console,
                title: display_title(&path),
                path,
            })
            .collect();
        // Um jogo PSX multi-disco tem um .m3u; os .chd que ele lista não
        // aparecem sozinhos.
        if console == Console::Psx {
            hide_discs_listed_in_m3u(&mut games);
        }
        match Tab::of(console) {
            Tab::Console(_) => main.extend(games),
            Tab::Extras => extras.extend(games),
        }
    }
    let mut consoles = Vec::new();
    for (tab, mut games) in [(Tab::Console(Tab::MAIN), main), (Tab::Extras, extras)] {
        games.sort_by_key(|g| (g.title.to_lowercase(), g.console.label()));
        if !games.is_empty() {
            consoles.push((tab, games));
        }
    }
    Library { consoles }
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

fn hide_discs_listed_in_m3u(games: &mut Vec<Game>) {
    let mut listed = Vec::new();
    for g in games.iter() {
        if g.path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() != Some("m3u") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&g.path) else {
            continue;
        };
        let base = g.path.parent().unwrap_or(Path::new(""));
        for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
            listed.push(base.join(line));
        }
    }
    games.retain(|g| !listed.contains(&g.path));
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
    fn scans_sorts_and_skips_empty_consoles() {
        let root = tmpdir("scan");
        fs::create_dir_all(root.join("snes")).unwrap();
        fs::create_dir_all(root.join("nes")).unwrap(); // vazio: some da tela
        fs::write(root.join("snes/Super Metroid (USA).sfc"), b"").unwrap();
        fs::write(root.join("snes/chrono trigger (USA).sfc"), b"").unwrap();
        fs::write(root.join("snes/leiame.txt"), b"").unwrap();
        fs::write(root.join("snes/._Super Metroid (USA).sfc"), b"").unwrap();

        let lib = scan(&root);
        assert_eq!(lib.consoles.len(), 1);
        let (c, games) = &lib.consoles[0];
        assert_eq!(*c, Tab::Console(Console::Snes));
        let titles: Vec<_> = games.iter().map(|g| g.title.as_str()).collect();
        assert_eq!(titles, ["chrono trigger", "Super Metroid"]);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn m3u_hides_its_discs() {
        let root = tmpdir("m3u");
        let psx = root.join("psx");
        fs::create_dir_all(&psx).unwrap();
        fs::write(psx.join("FF7 (Disc 1).chd"), b"").unwrap();
        fs::write(psx.join("FF7 (Disc 2).chd"), b"").unwrap();
        fs::write(psx.join("Final Fantasy VII (USA).m3u"), "FF7 (Disc 1).chd\nFF7 (Disc 2).chd\n").unwrap();
        fs::write(psx.join("Tekken 3 (USA).chd"), b"").unwrap();

        let lib = scan(&root);
        let titles: Vec<_> = lib.consoles[0].1.iter().map(|g| g.title.as_str()).collect();
        assert_eq!(titles, ["Final Fantasy VII", "Tekken 3"]);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn other_cores_share_the_extras_tab() {
        let root = tmpdir("extras");
        for d in ["snes", "nes", "psx", "genesis", "gameboy"] {
            fs::create_dir_all(root.join(d)).unwrap();
        }
        fs::write(root.join("snes/Super Metroid (USA).sfc"), b"").unwrap();
        fs::write(root.join("nes/Battletoads (USA).nes"), b"").unwrap();
        fs::write(root.join("gameboy/Tetris (World).gb"), b"").unwrap();
        fs::write(root.join("genesis/Sonic (USA).md"), b"").unwrap();
        fs::write(root.join("psx/Tekken 3 (USA).chd"), b"").unwrap();

        let lib = scan(&root);
        assert_eq!(lib.consoles.len(), 2);
        assert_eq!(lib.consoles[0].0, Tab::Console(Console::Snes));
        let (tab, games) = &lib.consoles[1];
        assert_eq!(*tab, Tab::Extras);
        let seen: Vec<_> = games.iter().map(|g| (g.title.as_str(), g.console)).collect();
        assert_eq!(
            seen,
            [
                ("Battletoads", Console::Nes),
                ("Sonic", Console::Genesis),
                ("Tekken 3", Console::Psx),
                ("Tetris", Console::Gb),
            ]
        );
        assert_eq!(lib.games_of(Console::Gb).len(), 1);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn without_snes_the_only_tab_is_extras() {
        let root = tmpdir("only-extras");
        fs::create_dir_all(root.join("nes")).unwrap();
        fs::write(root.join("nes/Battletoads (USA).nes"), b"").unwrap();
        let lib = scan(&root);
        assert_eq!(lib.consoles.len(), 1);
        assert_eq!(lib.consoles[0].0, Tab::Extras);
        let _ = fs::remove_dir_all(&root);
    }
}
