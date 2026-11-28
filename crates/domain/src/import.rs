//! A parte pura da importação (sem imagem, sem disco): casar o nome de uma
//! ROM com o nome de uma arte ou de uma linha das tabelas de infos do
//! SixteeN e do PolystnX.
//!
//! As tabelas (`infos_data.txt`) têm uma linha por jogo:
//! `CHAVE\tnome No-Intro\tano\teditora\tregião\t...`, com CHAVE = CRC32 da ROM
//! (SixteeN) ou serial do disco (PolystnX). O casamento tenta, nesta ordem:
//! 1. o nome exato (os arquivos costumam ter o nome No-Intro);
//! 2. o nome normalizado, sem as tags entre parênteses/colchetes e só com
//!    letras e números ("castlevaniasymphonyofthenight.chd" acha
//!    "Castlevania - Symphony of the Night (USA)"), preferindo a versão USA;
//! 3. a CHAVE (CRC32), quando a importação consegue calcular.

use std::collections::HashMap;

/// O nome sem tags, em minúsculas, só letras e números. O artigo do
/// No-Intro volta para a frente: "Legend of Zelda, The - A Link to the
/// Past" fica igual a "The Legend of Zelda - A Link to the Past".
pub fn normalize(name: &str) -> String {
    let moved;
    let name = match name.find(", The") {
        Some(i) if matches!(name[i + 5..].chars().next(), None | Some(' ') | Some('(')) => {
            moved = format!("The {}{}", &name[..i], &name[i + 5..]);
            moved.as_str()
        }
        _ => name,
    };
    let mut out = String::with_capacity(name.len());
    let mut depth = 0i32;
    for c in name.chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = (depth - 1).max(0),
            _ if depth == 0 && c.is_alphanumeric() => out.extend(c.to_lowercase()),
            _ => {}
        }
    }
    out
}

/// Os anos das tabelas, por nome exato, nome normalizado e chave.
#[derive(Debug, Default)]
pub struct YearTable {
    by_name: HashMap<String, String>,
    by_norm: HashMap<String, (String, bool)>,
    by_key: HashMap<String, String>,
}

impl YearTable {
    /// Soma as linhas de um `infos_data.txt`.
    pub fn add_infos_data(&mut self, text: &str) {
        for line in text.lines() {
            if line.trim().is_empty() || line.starts_with('#') {
                continue;
            }
            let mut f = line.split('\t');
            let (Some(key), Some(name), Some(year)) = (f.next(), f.next(), f.next()) else {
                continue;
            };
            let year = year.trim();
            if year.len() != 4 || !year.chars().all(|c| c.is_ascii_digit()) {
                continue;
            }
            self.by_key.insert(key.trim().to_ascii_uppercase(), year.to_string());
            self.by_name.entry(name.to_string()).or_insert_with(|| year.to_string());
            let usa = name.contains("USA");
            let norm = normalize(name);
            match self.by_norm.get(&norm) {
                // Fica a versão USA quando houver mais de uma.
                Some((_, true)) => {}
                Some((_, false)) if !usa => {}
                _ => {
                    self.by_norm.insert(norm, (year.to_string(), usa));
                }
            }
        }
    }

    pub fn len(&self) -> usize {
        self.by_key.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_key.is_empty()
    }

    /// O ano de uma ROM pelo nome do arquivo (sem extensão) e, se houver, a
    /// chave (CRC32 ou serial).
    pub fn year(&self, stem: &str, key: Option<&str>) -> Option<&str> {
        if let Some(y) = self.by_name.get(stem) {
            return Some(y);
        }
        if let Some(y) = key.and_then(|k| self.by_key.get(&k.to_ascii_uppercase())) {
            return Some(y);
        }
        self.by_norm.get(&normalize(stem)).map(|(y, _)| y.as_str())
    }
}

/// Acha, numa lista de nomes de arquivo de arte (com extensão), a arte de
/// uma ROM: nome exato primeiro, depois o normalizado.
pub fn find_art<'a>(stem: &str, files: &'a [String]) -> Option<&'a str> {
    let stem_of = |f: &'a String| f.rsplit_once('.').map(|(s, _)| s).unwrap_or(f);
    if let Some(f) = files.iter().find(|f| stem_of(f) == stem) {
        return Some(f);
    }
    let norm = normalize(stem);
    if norm.is_empty() {
        return None;
    }
    files.iter().find(|f| normalize(stem_of(f)) == norm).map(String::as_str)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DATA: &str = "\
# comentário
002C3021\tAkumajou Dracula (Japan)\t1991\tKonami\tJapan
B19ED489\tSuper Mario World (USA)\t1990\tNintendo\tUSA
ABCDEF01\tSuper Mario World (Europe)\t1992\tNintendo\tEurope
SLUS-00067\tCastlevania - Symphony of the Night (USA)\t1997\tKonami\tUSA
SLPS-00000\tCastlevania - Symphony of the Night (Japan)\t1997\tKonami\tJapan
DEADBEEF\tSem Ano (USA)\t\tX\tUSA
";

    #[test]
    fn normalize_drops_tags_and_punctuation() {
        assert_eq!(normalize("Castlevania - Symphony of the Night (USA)"), "castlevaniasymphonyofthenight");
        assert_eq!(normalize("castlevaniasymphonyofthenight"), "castlevaniasymphonyofthenight");
        assert_eq!(normalize("Donkey Kong Country (USA) (Rev 2) [!]"), "donkeykongcountry");
        assert_eq!(normalize("Legend of Zelda, The - A Link to the Past (USA)"), normalize("The Legend of Zelda - A Link to the Past"));
    }

    #[test]
    fn year_by_name_key_and_normalized() {
        let mut t = YearTable::default();
        t.add_infos_data(DATA);
        assert_eq!(t.year("Super Mario World (USA)", None), Some("1990"));
        assert_eq!(t.year("qualquer", Some("002c3021")), Some("1991"));
        assert_eq!(t.year("castlevaniasymphonyofthenight", None), Some("1997"));
        // Normalizado prefere a versão USA.
        assert_eq!(t.year("Super Mario World", None), Some("1990"));
        assert_eq!(t.year("Sem Ano (USA)", None), None);
        assert_eq!(t.year("Outro Jogo", None), None);
    }

    #[test]
    fn art_exact_then_normalized() {
        let files = vec![
            "Donkey Kong Country (USA).png".to_string(),
            "Super Metroid (Japan, USA) (En,Ja).png".to_string(),
        ];
        assert_eq!(find_art("Donkey Kong Country (USA)", &files), Some("Donkey Kong Country (USA).png"));
        assert_eq!(find_art("Super Metroid (USA)", &files), Some("Super Metroid (Japan, USA) (En,Ja).png"));
        assert_eq!(find_art("F-Zero (USA)", &files), None);
    }
}
