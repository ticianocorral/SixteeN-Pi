//! A info embaixo da capa: só o ano de lançamento.
//!
//! Vem de `media/<console>/infos.tsv` (gerado pelo script de importação a
//! partir das tabelas do SixteeN e do PolystnX), uma linha por jogo:
//! `<nome da rom sem extensão>\t<ano>`. Colunas a mais são ignoradas.

use std::collections::HashMap;
use std::path::Path;

/// O ano de cada jogo de um console, por nome da ROM sem extensão.
#[derive(Debug, Clone, Default)]
pub struct InfoTable(HashMap<String, String>);

impl InfoTable {
    pub fn parse(text: &str) -> InfoTable {
        let map = text
            .lines()
            .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
            .filter_map(|l| {
                let mut it = l.split('\t');
                let key = it.next()?.trim().to_string();
                let year = it.next()?.trim();
                (!year.is_empty()).then(|| (key, year.to_string()))
            })
            .collect();
        InfoTable(map)
    }

    pub fn load(path: &Path) -> InfoTable {
        std::fs::read_to_string(path).map(|t| InfoTable::parse(&t)).unwrap_or_default()
    }

    /// O ano da ROM, se a tabela tiver.
    pub fn year(&self, rom: &Path) -> Option<&str> {
        let stem = rom.file_stem().and_then(|s| s.to_str())?;
        self.0.get(stem).map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn year_by_rom_name() {
        let t = InfoTable::parse("Super Mario World (USA)\t1990\tNintendo\n# comentário\nF-Zero (USA)\t\n");
        assert_eq!(t.year(Path::new("/j/snes/Super Mario World (USA).zip")), Some("1990"));
        assert_eq!(t.year(Path::new("/j/snes/F-Zero (USA).sfc")), None);
        assert_eq!(t.year(Path::new("/j/snes/Outro.sfc")), None);
    }
}
