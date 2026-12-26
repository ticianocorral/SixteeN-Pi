//! A história de cada jogo: quando foi ligado pela primeira vez, quanto
//! tempo já rodou, as últimas partidas e se foi zerado. Um arquivo de texto
//! por jogo em `saves/history/<console>/<rom>.txt`, à parte do `.srm`: um
//! problema aqui nunca encosta no progresso do jogador.
//!
//! O Pi 3 não tem relógio próprio: sem rede desde que ligou, a partida
//! conta as horas mas fica sem data (`None`).

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use crate::Console;

/// Partida mais curta que isto não entra na história (abriu e fechou).
pub const MIN_PLAY_S: u64 = 60;
/// Quantas partidas ficam guardadas uma a uma.
const LAST_PLAYS: usize = 3;

const MONTHS: [&str; 12] = [
    "janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto", "setembro", "outubro", "novembro",
    "dezembro",
];

/// Um dia do calendário, na hora local.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

impl Date {
    /// O dia de `secs` (segundos desde 1970, já com o fuso somado).
    pub fn from_local_secs(secs: i64) -> Self {
        // Dias → data civil (algoritmo de Howard Hinnant).
        let z = secs.div_euclid(86_400) + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z.rem_euclid(146_097);
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
        let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
        let year = (yoe + era * 400) as i32 + (month <= 2) as i32;
        Date { year, month, day }
    }

    /// Dias desde 1970.
    fn days(self) -> i64 {
        let y = self.year as i64 - (self.month <= 2) as i64;
        let era = y.div_euclid(400);
        let yoe = y.rem_euclid(400);
        let mp = (self.month as i64 + 9) % 12;
        let doy = (153 * mp + 2) / 5 + self.day as i64 - 1;
        era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
    }

    fn parse(s: &str) -> Option<Self> {
        let mut it = s.trim().splitn(3, '-').map(|p| p.parse::<u32>().ok());
        let (year, month, day) = (it.next()??, it.next()??, it.next()??);
        let ok = (1970..=9999).contains(&year) && (1..=12).contains(&month) && (1..=31).contains(&day);
        ok.then_some(Date { year: year as i32, month, day })
    }

    fn month_name(self) -> &'static str {
        MONTHS[(self.month as usize - 1).min(11)]
    }

    /// "3 de maio de 2026".
    pub fn long(self) -> String {
        format!("{} de {} de {}", self.day, self.month_name(), self.year)
    }

    /// "3 mai 2026".
    pub fn short(self) -> String {
        let m: String = self.month_name().chars().take(3).collect();
        format!("{} {m} {}", self.day, self.year)
    }

    /// Visto de `today`: "hoje", "ontem", "20 de dezembro" ou, de outro
    /// ano, a data inteira.
    pub fn relative(self, today: Option<Date>) -> String {
        match today {
            Some(t) if t == self => "hoje".into(),
            Some(t) if t.days() - self.days() == 1 => "ontem".into(),
            Some(t) if t.year == self.year => format!("{} de {}", self.day, self.month_name()),
            _ => self.long(),
        }
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// Uma partida: o dia (se o relógio estava certo) e quanto durou.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Play {
    pub date: Option<Date>,
    pub seconds: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct History {
    /// O dia da primeira partida (`None`: nunca jogado, ou sem relógio).
    pub first: Option<Date>,
    pub seconds: u64,
    pub plays: u32,
    /// Marcado pelo jogador na ficha do jogo.
    pub beaten: bool,
    pub beaten_on: Option<Date>,
    /// As últimas partidas, da mais nova para a mais velha.
    pub last: Vec<Play>,
}

/// A pasta das histórias, dentro da dos saves: a pasta da rede continua só
/// com `roms/`, `saves/`, `assets/` e `bios/`, e quem copia os saves leva junto.
pub fn history_dir(save_dir: &Path) -> PathBuf {
    save_dir.join("history")
}

/// O arquivo da história de `rom`.
pub fn history_path(dir: &Path, console: Console, rom: &Path) -> PathBuf {
    let stem = rom.file_stem().and_then(|s| s.to_str()).unwrap_or("jogo");
    dir.join(console.dir_name()).join(format!("{stem}.txt"))
}

impl History {
    /// Lê o arquivo; sem arquivo, uma história vazia. Um erro de leitura
    /// volta como erro: quem chama não pode gravar por cima.
    pub fn load(path: &Path) -> io::Result<Self> {
        match std::fs::read(path) {
            Ok(b) => Ok(Self::parse(&String::from_utf8_lossy(&b))),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e),
        }
    }

    /// Grava num temporário e renomeia: a energia pode cair no meio.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d)?;
        }
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, self.to_string())?;
        std::fs::rename(&tmp, path)
    }

    /// Linhas que não entende são puladas.
    pub fn parse(text: &str) -> Self {
        let mut h = Self::default();
        for (key, value) in text.lines().filter_map(|l| l.split_once('=')) {
            let value = value.trim();
            match key.trim() {
                "primeira" => h.first = Date::parse(value),
                "segundos" => h.seconds = value.parse().unwrap_or(0),
                "partidas" => h.plays = value.parse().unwrap_or(0),
                "zerado" => {
                    h.beaten = true;
                    h.beaten_on = Date::parse(value);
                }
                "partida" if h.last.len() < LAST_PLAYS => {
                    if let Some((d, s)) = value.split_once(' ') {
                        if let Ok(seconds) = s.trim().parse() {
                            h.last.push(Play { date: Date::parse(d), seconds });
                        }
                    }
                }
                _ => {}
            }
        }
        h
    }

    /// Esta história com mais uma partida. Curta demais, fica como está.
    pub fn with_play(&self, seconds: u64, date: Option<Date>) -> Self {
        let mut h = self.clone();
        if seconds < MIN_PLAY_S {
            return h;
        }
        if h.plays == 0 {
            h.first = date;
        }
        h.plays += 1;
        h.seconds += seconds;
        h.last.insert(0, Play { date, seconds });
        h.last.truncate(LAST_PLAYS);
        h
    }

    /// A linha da tela do cartucho entrando.
    pub fn headline(&self) -> String {
        match (self.plays, self.first) {
            (0, _) => "Primeira vez deste cartucho".into(),
            (_, Some(d)) => format!("Primeira execução: {} · {}", d.long(), duration(self.seconds)),
            (_, None) => format!("{} de jogo", duration(self.seconds)),
        }
    }
}

impl fmt::Display for History {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let day = |d: Option<Date>, none: &str| d.map_or(none.to_string(), |d| d.to_string());
        if let Some(d) = self.first {
            writeln!(f, "primeira = {d}")?;
        }
        writeln!(f, "segundos = {}", self.seconds)?;
        writeln!(f, "partidas = {}", self.plays)?;
        if self.beaten {
            writeln!(f, "zerado = {}", day(self.beaten_on, "sim"))?;
        }
        for p in &self.last {
            writeln!(f, "partida = {} {}", day(p.date, "-"), p.seconds)?;
        }
        Ok(())
    }
}

/// "42 min", "14 h", "14 h 05 min".
pub fn duration(seconds: u64) -> String {
    match (seconds / 3600, seconds / 60 % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m:02} min"),
    }
}

/// "0:07", "12:40", "1:02:03": a partida em andamento.
pub fn stopwatch(seconds: u64) -> String {
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(year: i32, month: u32, day: u32) -> Date {
        Date { year, month, day }
    }

    #[test]
    fn days_become_dates_and_back() {
        assert_eq!(Date::from_local_secs(0), d(1970, 1, 1));
        assert_eq!(Date::from_local_secs(951_782_400), d(2000, 2, 29));
        assert_eq!(Date::from_local_secs(1_798_329_599), d(2026, 12, 26));
        assert_eq!(Date::from_local_secs(1_798_329_600), d(2026, 12, 27));
        for n in (0..40_000).step_by(17) {
            assert_eq!(Date::from_local_secs(n * 86_400).days(), n);
        }
    }

    #[test]
    fn dates_read_like_a_person_would_say() {
        let today = Some(d(2027, 1, 1));
        assert_eq!(d(2027, 1, 1).relative(today), "hoje");
        assert_eq!(d(2026, 12, 31).relative(today), "ontem");
        assert_eq!(d(2026, 12, 20).relative(today), "20 de dezembro de 2026");
        assert_eq!(d(2026, 3, 9).relative(Some(d(2026, 12, 1))), "9 de março");
        assert_eq!(d(2026, 3, 9).short(), "9 mar 2026");
        assert_eq!(d(2026, 5, 3).relative(None), "3 de maio de 2026");
    }

    #[test]
    fn plays_add_up_and_short_ones_do_not_count() {
        let h = History::default().with_play(59, Some(d(2026, 5, 3)));
        assert_eq!(h, History::default());
        let mut h = h.with_play(2520, Some(d(2026, 5, 3)));
        assert_eq!((h.first, h.plays, h.seconds), (Some(d(2026, 5, 3)), 1, 2520));
        for _ in 0..4 {
            h = h.with_play(60, None);
        }
        assert_eq!((h.plays, h.seconds, h.last.len()), (5, 2760, 3));
        assert_eq!(h.headline(), "Primeira execução: 3 de maio de 2026 · 46 min");
    }

    #[test]
    fn without_a_clock_the_first_day_is_not_made_up_later() {
        let h = History::default().with_play(600, None).with_play(600, Some(d(2026, 5, 3)));
        assert_eq!(h.first, None);
        assert_eq!(h.headline(), "20 min de jogo");
        assert_eq!(History::default().headline(), "Primeira vez deste cartucho");
    }

    #[test]
    fn file_round_trip_and_garbage() {
        let root = std::env::temp_dir().join(format!("retroplay-history-{}", std::process::id()));
        let dir = history_dir(&root.join("saves"));
        let path = history_path(&dir, Console::Snes, Path::new("/j/snes/Zelda (USA) (Rev 1.1).sfc"));
        assert_eq!(path, root.join("saves/history/snes/Zelda (USA) (Rev 1.1).txt"));
        assert_eq!(History::load(&path).unwrap(), History::default());
        let mut h = History::default().with_play(3700, Some(d(2026, 5, 3))).with_play(90, None);
        h.beaten = true;
        h.save(&path).unwrap();
        assert_eq!(History::load(&path).unwrap(), h);
        h.beaten_on = Some(d(2026, 6, 21));
        h.save(&path).unwrap();
        assert_eq!(History::load(&path).unwrap(), h);
        let _ = std::fs::remove_dir_all(&root);
        let h = History::parse("lixo\nsegundos = abc\nprimeira = 2026-13-40\npartida = x\npartidas = 2");
        assert_eq!(h, History { plays: 2, ..Default::default() });
    }

    #[test]
    fn durations() {
        assert_eq!(duration(2520), "42 min");
        assert_eq!(duration(50_400), "14 h");
        assert_eq!(duration(3900), "1 h 05 min");
        assert_eq!(stopwatch(7), "0:07");
        assert_eq!(stopwatch(3723), "1:02:03");
    }
}
