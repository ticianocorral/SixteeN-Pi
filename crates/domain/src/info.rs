//! As infos embaixo da capa: só ano, editora e região.
//!
//! Vêm de `media/<console>/infos.tsv` (gerado pelo script de importação a
//! partir das tabelas do SixteeN e do PolystnX), uma linha por jogo:
//! `<nome da rom sem extensão>\t<ano>\t<editora>\t<região>`. Sem a linha,
//! a região sai das tags No-Intro do nome do arquivo.

use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GameInfo {
    pub year: Option<String>,
    pub publisher: Option<String>,
    pub region: Option<String>,
}

impl GameInfo {
    /// "1990 · Nintendo · USA", pulando o que faltar.
    pub fn line(&self) -> String {
        [&self.year, &self.publisher, &self.region]
            .into_iter()
            .flatten()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(" · ")
    }
}

/// A região pelas tags do No-Intro: "(USA)", "(Europe)", "(Japan)",
/// "(Brazil)", "(World)", "(USA, Europe)"...
pub fn region_from_name(stem: &str) -> Option<String> {
    for group in stem.split('(').skip(1) {
        let tag = group.split(')').next().unwrap_or("");
        let names: Vec<&str> = tag
            .split(',')
            .map(str::trim)
            .filter_map(|t| match t {
                "USA" => Some("USA"),
                "Europe" => Some("Europa"),
                "Japan" => Some("Japão"),
                "Brazil" => Some("Brasil"),
                "World" => Some("Mundo"),
                "Korea" => Some("Coreia"),
                _ => None,
            })
            .collect();
        if !names.is_empty() {
            return Some(names.join(", "));
        }
    }
    None
}

/// A tabela de um console, por nome da ROM sem extensão.
#[derive(Debug, Clone, Default)]
pub struct InfoTable(HashMap<String, GameInfo>);

impl InfoTable {
    pub fn parse(text: &str) -> InfoTable {
        let field = |s: Option<&str>| s.map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
        let map = text
            .lines()
            .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
            .filter_map(|l| {
                let mut it = l.split('\t');
                let key = it.next()?.trim().to_string();
                let info = GameInfo {
                    year: field(it.next()),
                    publisher: field(it.next()),
                    region: field(it.next()),
                };
                Some((key, info))
            })
            .collect();
        InfoTable(map)
    }

    pub fn load(path: &Path) -> InfoTable {
        std::fs::read_to_string(path).map(|t| InfoTable::parse(&t)).unwrap_or_default()
    }

    /// As infos de uma ROM; a região cai para as tags do nome.
    pub fn get(&self, rom: &Path) -> GameInfo {
        let stem = rom.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        let mut info = self.0.get(stem).cloned().unwrap_or_default();
        if info.region.is_none() {
            info.region = region_from_name(stem);
        }
        info
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn region_from_tags() {
        assert_eq!(region_from_name("Super Mario World (USA)").as_deref(), Some("USA"));
        assert_eq!(region_from_name("Zelda (USA, Europe)").as_deref(), Some("USA, Europa"));
        assert_eq!(region_from_name("Rockman (Japan) (Rev 1)").as_deref(), Some("Japão"));
        assert_eq!(region_from_name("Hack (Beta)"), None);
    }

    #[test]
    fn table_then_fallback() {
        let t = InfoTable::parse("Super Mario World (USA)\t1990\tNintendo\t\n# comentário\n");
        let smw = t.get(Path::new("/j/snes/Super Mario World (USA).zip"));
        assert_eq!(smw.line(), "1990 · Nintendo · USA");
        let other = t.get(Path::new("/j/snes/F-Zero (Japan).sfc"));
        assert_eq!(other.line(), "Japão");
    }
}
