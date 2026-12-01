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

use crate::info::GameInfo;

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

/// As infos das tabelas (ano, editora, região, nota, tempo para zerar), por
/// nome exato, nome normalizado e chave. Só entram linhas com ano.
#[derive(Debug, Default)]
pub struct YearTable {
    by_name: HashMap<String, GameInfo>,
    by_norm: HashMap<String, (GameInfo, bool)>,
    by_key: HashMap<String, GameInfo>,
}

/// Uma linha de `infos_data.txt` (depois da chave, do nome e do ano):
/// editora, região e as notas e tempos. O SixteeN tem quatro colunas no
/// fim (nota IGDB, nota da crítica, HLTB main, HLTB extra); o PolystnX tem
/// três (nota, main, extra).
fn row_info(f: &mut std::str::Split<'_, char>, year: Option<&str>) -> GameInfo {
    let text = |v: Option<&str>| v.map(str::trim).filter(|s| !s.is_empty() && *s != "-").map(str::to_string);
    let publisher = text(f.next());
    let region = text(f.next());
    let rest: Vec<Option<u32>> = f.map(|v| v.trim().parse().ok()).collect();
    let get = |i: usize| rest.get(i).copied().flatten();
    let (rating, main_min, extra_min) = if rest.len() >= 4 {
        (get(0).or(get(1)), get(2), get(3))
    } else {
        (get(0), get(1), get(2))
    };
    GameInfo { year: year.map(str::to_string), publisher, region, rating, main_min, extra_min }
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
            // Sem ano a linha ainda vale pela editora, nota e tempos; só
            // fica de fora a que não tem nada além do nome e da região.
            let year = Some(year.trim()).filter(|y| y.len() == 4 && y.chars().all(|c| c.is_ascii_digit()));
            let info = row_info(&mut f, year);
            if info.year.is_none()
                && info.publisher.is_none()
                && info.rating.is_none()
                && info.main_min.is_none()
                && info.extra_min.is_none()
            {
                continue;
            }
            self.by_key.insert(key.trim().to_ascii_uppercase(), info.clone());
            self.by_name.entry(name.to_string()).or_insert_with(|| info.clone());
            let usa = name.contains("USA");
            let norm = normalize(name);
            match self.by_norm.get(&norm) {
                // Fica a versão USA quando houver mais de uma.
                Some((_, true)) => {}
                Some((_, false)) if !usa => {}
                _ => {
                    self.by_norm.insert(norm, (info, usa));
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

    /// As infos de uma ROM pelo nome do arquivo (sem extensão) e, se houver,
    /// a chave (CRC32 ou serial).
    pub fn get(&self, stem: &str, key: Option<&str>) -> Option<&GameInfo> {
        if let Some(i) = self.by_name.get(stem) {
            return Some(i);
        }
        if let Some(i) = key.and_then(|k| self.by_key.get(&k.to_ascii_uppercase())) {
            return Some(i);
        }
        self.by_norm.get(&normalize(stem)).map(|(i, _)| i)
    }

    /// O ano de uma ROM (ver `get`).
    pub fn year(&self, stem: &str, key: Option<&str>) -> Option<&str> {
        self.get(stem, key)?.year.as_deref()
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
C0FFEE00\tSo Regiao (USA)\t\t\tUSA\t\t\t\t
";

    #[test]
    fn full_rows_from_both_apps() {
        let mut t = YearTable::default();
        // SixteeN: nota, crítica, main, extra. PolystnX: nota, main, extra.
        t.add_infos_data("F194D00A\tAero Fighters (USA)\t1993\tMco River\tUSA\t\t\t49\t86\n");
        t.add_infos_data("SLUS-00007\tAlien Trilogy (USA)\t1996\tAcclaim / Fox Interactive\tUSA\t68\t427\t437\n");
        let a = t.get("Aero Fighters (USA)", None).unwrap();
        assert_eq!((a.publisher.as_deref(), a.rating, a.main_min, a.extra_min), (Some("Mco River"), None, Some(49), Some(86)));
        let b = t.get("Alien Trilogy (USA)", None).unwrap();
        assert_eq!((b.rating, b.main_min, b.extra_min), (Some(68), Some(427), Some(437)));
    }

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
    fn rows_without_year_keep_the_rest() {
        let mut t = YearTable::default();
        t.add_infos_data(DATA);
        t.add_infos_data("832C0CB6\tBugs Bunny - Rabbit Rampage (USA)\t\t\tUSA\t61\t\t222\t420\n");
        let b = t.get("Bugs Bunny - Rabbit Rampage (USA)", None).unwrap();
        assert_eq!((b.year.as_deref(), b.rating, b.main_min, b.extra_min), (None, Some(61), Some(222), Some(420)));
        assert_eq!(t.get("Sem Ano (USA)", None).unwrap().publisher.as_deref(), Some("X"));
        // Só nome e região: nada a mostrar, fica de fora.
        assert!(t.get("So Regiao (USA)", None).is_none());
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
