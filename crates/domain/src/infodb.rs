//! O banco de infos dos jogos, fixo no binário: as tabelas do SixteeN (SNES,
//! por CRC32) e do PolystnX (PSX, por serial), com nome, ano, editora,
//! região, nota (IGDB) e tempo para zerar (HowLongToBeat). Casado pelo nome
//! da ROM (exato, depois normalizado, preferindo a versão USA).
//!
//! As tabelas são lidas uma vez, na primeira consulta (o sistema adianta
//! isso numa thread ao ligar). Um `assets/<console>/infos/<rom>.txt` do
//! usuário, se houver, vale por cima do banco (ver `GameInfo::fill_from`).

use std::path::Path;
use std::sync::OnceLock;

use crate::import::YearTable;
use crate::info::GameInfo;
use crate::Console;

const SNES_DATA: &str = include_str!("../data/infos_snes.tsv");
const PSX_DATA: &str = include_str!("../data/infos_psx.tsv");

static SNES: OnceLock<YearTable> = OnceLock::new();
static PSX: OnceLock<YearTable> = OnceLock::new();

fn build(text: &str) -> YearTable {
    let mut t = YearTable::default();
    t.add_infos_data(text);
    t
}

/// A tabela do console, se houver (NES e Genesis ainda não têm).
pub fn table(console: Console) -> Option<&'static YearTable> {
    match console {
        Console::Snes => Some(SNES.get_or_init(|| build(SNES_DATA))),
        Console::Psx => Some(PSX.get_or_init(|| build(PSX_DATA))),
        Console::Nes | Console::Genesis => None,
    }
}

/// As infos do banco para uma ROM, pelo nome do arquivo.
pub fn lookup(console: Console, rom: &Path) -> Option<GameInfo> {
    let stem = rom.file_stem()?.to_str()?;
    table(console)?.get(stem, None).cloned()
}

/// As infos de um jogo: o arquivo do usuário (`infos/<rom>.txt`) por cima
/// do banco.
pub fn game_info(console: Console, rom: &Path, user: Option<&GameInfo>) -> Option<GameInfo> {
    let db = lookup(console, rom);
    match (user, db) {
        (Some(u), Some(d)) => {
            let mut i = u.clone();
            i.fill_from(&d);
            Some(i)
        }
        (Some(u), None) => Some(u.clone()),
        (None, d) => d,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_games_from_both_tables() {
        let aero = lookup(Console::Snes, Path::new("/r/snes/Aero Fighters (USA).zip")).unwrap();
        assert_eq!(aero.year.as_deref(), Some("1993"));
        assert_eq!(aero.publisher.as_deref(), Some("Mco River"));
        let crash = lookup(Console::Psx, Path::new("/r/psx/Crash Bandicoot - Warped (USA).chd")).unwrap();
        assert_eq!(crash.year.as_deref(), Some("1998"));
        // Nome solto, sem tags: o normalizado acha.
        assert!(lookup(Console::Psx, Path::new("/r/psx/castlevaniasymphonyofthenight.chd")).is_some());
        assert!(lookup(Console::Nes, Path::new("/r/nes/x.nes")).is_none());
    }

    #[test]
    fn user_file_wins() {
        let user = GameInfo { year: Some("1990".into()), ..GameInfo::default() };
        let i = game_info(Console::Snes, Path::new("Aero Fighters (USA).zip"), Some(&user)).unwrap();
        assert_eq!(i.year.as_deref(), Some("1990"));
        assert_eq!(i.publisher.as_deref(), Some("Mco River"));
    }
}
