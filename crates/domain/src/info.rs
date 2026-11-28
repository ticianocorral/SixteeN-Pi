//! A info embaixo da capa: só o ano de lançamento.
//!
//! Um arquivo por jogo em `assets/<console>/infos/<nome da rom>.txt`, gerado
//! pela importação (tabelas do SixteeN e do PolystnX) e editável pela rede:
//!
//! ```text
//! # Super Mario World (USA)
//! ano = 1991
//! ```
//!
//! Linha com `#` é comentário; chave desconhecida é ignorada (sobra espaço
//! para mais infos no futuro).

use std::collections::HashMap;
use std::path::Path;

/// O ano de cada jogo de um console, por nome da ROM sem extensão.
#[derive(Debug, Clone, Default)]
pub struct InfoTable(HashMap<String, String>);

/// O texto de um `infos/<rom>.txt` para o ano dado.
pub fn info_file(stem: &str, year: &str) -> String {
    format!("# {stem}\nano = {year}\n")
}

/// O ano de um `infos/<rom>.txt`.
pub fn parse_info(text: &str) -> Option<String> {
    text.lines()
        .map(|l| l.split('#').next().unwrap_or("").trim())
        .filter_map(|l| l.split_once('='))
        .find(|(k, _)| matches!(k.trim(), "ano" | "year"))
        .map(|(_, v)| v.trim().trim_matches('"').to_string())
        .filter(|v| !v.is_empty())
}

impl InfoTable {
    /// Lê todos os `.txt` de `infos/`. Pasta que não existe = tabela vazia.
    pub fn load(dir: &Path) -> InfoTable {
        let Ok(rd) = std::fs::read_dir(dir) else {
            return InfoTable::default();
        };
        let map = rd
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("txt"))
            .filter_map(|p| {
                let stem = p.file_stem()?.to_str()?.to_string();
                let year = parse_info(&std::fs::read_to_string(&p).ok()?)?;
                Some((stem, year))
            })
            .collect();
        InfoTable(map)
    }

    /// O ano da ROM, se houver.
    pub fn year(&self, rom: &Path) -> Option<&str> {
        let stem = rom.file_stem().and_then(|s| s.to_str())?;
        self.0.get(stem).map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_year_lines() {
        assert_eq!(parse_info(&info_file("Super Mario World (USA)", "1991")).as_deref(), Some("1991"));
        assert_eq!(parse_info("# só comentário\nano =\n"), None);
        assert_eq!(parse_info("editora = Nintendo\nano = 1992 # japão: 1990\n").as_deref(), Some("1992"));
    }

    #[test]
    fn loads_one_file_per_game() {
        let dir = std::env::temp_dir().join(format!("retroplay-infos-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Super Mario World (USA).txt"), info_file("Super Mario World (USA)", "1991")).unwrap();
        std::fs::write(dir.join("F-Zero (USA).txt"), "ano =\n").unwrap();
        std::fs::write(dir.join("lixo.png"), b"").unwrap();
        let t = InfoTable::load(&dir);
        assert_eq!(t.year(Path::new("/r/snes/Super Mario World (USA).zip")), Some("1991"));
        assert_eq!(t.year(Path::new("/r/snes/F-Zero (USA).sfc")), None);
        assert_eq!(InfoTable::load(&dir.join("nada")).year(Path::new("x.sfc")), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
