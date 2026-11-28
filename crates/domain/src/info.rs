//! As infos de cada jogo: ano (embaixo da capa, na lista) e, no painel do
//! "4:3 + console", editora, região, nota e tempo para zerar.
//!
//! Um arquivo por jogo em `assets/<console>/infos/<nome da rom>.txt`, gerado
//! pela importação (tabelas do SixteeN e do PolystnX: IGDB e HowLongToBeat)
//! e editável pela rede:
//!
//! ```text
//! # Aero Fighters (USA)
//! ano = 1993
//! editora = Mco River
//! regiao = USA
//! nota = 68
//! zerar = 49
//! completo = 86
//! ```
//!
//! `zerar` e `completo` em minutos. Linha com `#` é comentário; chave
//! desconhecida é ignorada.

use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GameInfo {
    pub year: Option<String>,
    pub publisher: Option<String>,
    pub region: Option<String>,
    /// Nota do IGDB, 0 a 100.
    pub rating: Option<u32>,
    /// HowLongToBeat, em minutos: a história e tudo.
    pub main_min: Option<u32>,
    pub extra_min: Option<u32>,
}

impl GameInfo {
    /// Preenche o que falta com `other` (o que já existe fica: pode ter
    /// sido editado à mão).
    pub fn fill_from(&mut self, other: &GameInfo) {
        let f = |a: &mut Option<String>, b: &Option<String>| {
            if a.is_none() {
                a.clone_from(b);
            }
        };
        f(&mut self.year, &other.year);
        f(&mut self.publisher, &other.publisher);
        f(&mut self.region, &other.region);
        self.rating = self.rating.or(other.rating);
        self.main_min = self.main_min.or(other.main_min);
        self.extra_min = self.extra_min.or(other.extra_min);
    }

    pub fn is_empty(&self) -> bool {
        *self == GameInfo::default()
    }
}

/// "49 min", "7 h", "1 h 26 min".
pub fn human_minutes(m: u32) -> String {
    match (m / 60, m % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

/// O texto de um `infos/<rom>.txt`.
pub fn info_file(stem: &str, info: &GameInfo) -> String {
    let mut out = format!("# {stem}\n");
    let mut put = |k: &str, v: Option<String>| {
        if let Some(v) = v {
            out.push_str(&format!("{k} = {v}\n"));
        }
    };
    put("ano", info.year.clone());
    put("editora", info.publisher.clone());
    put("regiao", info.region.clone());
    put("nota", info.rating.map(|n| n.to_string()));
    put("zerar", info.main_min.map(|n| n.to_string()));
    put("completo", info.extra_min.map(|n| n.to_string()));
    out
}

/// Lê um `infos/<rom>.txt`.
pub fn parse_info(text: &str) -> GameInfo {
    let mut info = GameInfo::default();
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let v = v.trim().trim_matches('"');
        if v.is_empty() {
            continue;
        }
        let num = || v.parse::<u32>().ok();
        match k.trim() {
            "ano" | "year" => info.year = Some(v.to_string()),
            "editora" | "publisher" => info.publisher = Some(v.to_string()),
            "regiao" | "região" | "region" => info.region = Some(v.to_string()),
            "nota" | "rating" => info.rating = num(),
            "zerar" => info.main_min = num(),
            "completo" => info.extra_min = num(),
            _ => {}
        }
    }
    info
}

/// As infos dos jogos de um console, por nome da ROM sem extensão.
#[derive(Debug, Clone, Default)]
pub struct InfoTable(HashMap<String, GameInfo>);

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
                let info = parse_info(&std::fs::read_to_string(&p).ok()?);
                (!info.is_empty()).then_some((stem, info))
            })
            .collect();
        InfoTable(map)
    }

    pub fn get(&self, rom: &Path) -> Option<&GameInfo> {
        let stem = rom.file_stem().and_then(|s| s.to_str())?;
        self.0.get(stem)
    }

    /// O ano da ROM, se houver.
    pub fn year(&self, rom: &Path) -> Option<&str> {
        self.get(rom)?.year.as_deref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn aero() -> GameInfo {
        GameInfo {
            year: Some("1993".into()),
            publisher: Some("Mco River".into()),
            region: Some("USA".into()),
            rating: None,
            main_min: Some(49),
            extra_min: Some(86),
        }
    }

    #[test]
    fn roundtrip_and_old_files() {
        assert_eq!(parse_info(&info_file("Aero Fighters (USA)", &aero())), aero());
        // O arquivo antigo, só com o ano, continua valendo.
        assert_eq!(parse_info("# x\nano = 1991\n").year.as_deref(), Some("1991"));
        assert_eq!(parse_info("ano =\nnota = abc\n"), GameInfo::default());
    }

    #[test]
    fn fill_keeps_what_was_edited() {
        let mut edited = GameInfo { year: Some("1990".into()), ..GameInfo::default() };
        edited.fill_from(&aero());
        assert_eq!(edited.year.as_deref(), Some("1990"));
        assert_eq!(edited.publisher.as_deref(), Some("Mco River"));
        assert_eq!(edited.extra_min, Some(86));
    }

    #[test]
    fn minutes_read_well() {
        assert_eq!(human_minutes(49), "49 min");
        assert_eq!(human_minutes(420), "7 h");
        assert_eq!(human_minutes(86), "1 h 26 min");
    }

    #[test]
    fn loads_one_file_per_game() {
        let dir = std::env::temp_dir().join(format!("retroplay-infos-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Aero Fighters (USA).txt"), info_file("Aero Fighters (USA)", &aero())).unwrap();
        std::fs::write(dir.join("F-Zero (USA).txt"), "ano =\n").unwrap();
        std::fs::write(dir.join("lixo.png"), b"").unwrap();
        let t = InfoTable::load(&dir);
        assert_eq!(t.year(Path::new("/r/snes/Aero Fighters (USA).zip")), Some("1993"));
        assert_eq!(t.get(Path::new("/r/snes/Aero Fighters (USA).zip")).unwrap().main_min, Some(49));
        assert_eq!(t.year(Path::new("/r/snes/F-Zero (USA).sfc")), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
