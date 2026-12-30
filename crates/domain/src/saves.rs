//! Onde o progresso fica, igual ao console original: a bateria do cartucho
//! (SRAM), um arquivo `.srm` por jogo, como cada cartucho tinha a sua. Os
//! estados salvos (menu do jogo) ficam à parte, em `slots.rs`.

use std::ops::Range;
use std::path::{Path, PathBuf};

use crate::Console;

/// O arquivo de save de `rom` dentro de `save_dir`.
pub fn save_path(save_dir: &Path, console: Console, rom: &Path) -> PathBuf {
    let stem = rom.file_stem().and_then(|s| s.to_str()).unwrap_or("jogo");
    save_dir.join(console.dir_name()).join(format!("{stem}.srm"))
}

/// De quantos em quantos quadros o save é comparado com o que está no disco
/// (~2 s a 60 fps). Gravado só quando muda: no Pi a energia pode cair a
/// qualquer hora, então o save não pode esperar a saída do jogo.
pub const SAVE_CHECK_FRAMES: u32 = 120;

/// O cartucho guarda progresso? Só diz que não com certeza: SNES com Super
/// FX e o cabeçalho marcando "sem bateria" (Star Fox). O core mostra a RAM
/// de trabalho do chip como se fosse save, ela muda o tempo todo, e o
/// arquivo era regravado no cartão a cada 2 s. Na dúvida, guarda.
pub fn has_battery(rom: &[u8]) -> bool {
    // Tipo do cartucho: 0x13 e 0x14 são Super FX sem bateria; 0x15 e 0x1A, com.
    !lorom_header(rom).is_some_and(|h| matches!(h[0x16], 0x13 | 0x14))
}

/// O cabeçalho (0x7FC0) de um cartucho LoROM de SNES, se o checksum fecha.
/// Super FX e SA-1 são sempre LoROM.
fn lorom_header(rom: &[u8]) -> Option<&[u8]> {
    // Alguns dumps têm 512 bytes de cabeçalho do copiador na frente.
    let rom = if rom.len() % 1024 == 512 { &rom[512..] } else { rom };
    let h = rom.get(0x7FC0..0x7FE0)?;
    let word = |i: usize| u16::from_le_bytes([h[i], h[i + 1]]);
    // 0x20 = LoROM, 0x23 = SA-1 (o bit 0x10 é só a velocidade).
    (word(0x1C) ^ word(0x1E) == 0xFFFF && matches!(h[0x15] & 0x2F, 0x20 | 0x23)).then_some(h)
}

/// Onde fica o save dentro da RAM do cartucho, nos jogos em que o resto
/// dela é rascunho do chip (Super FX, SA-1) e muda o tempo todo. Medido
/// rodando cada jogo; na dúvida, fica de fora e vale a regra geral de
/// `SaveGate`.
fn save_zone(rom: &[u8]) -> Option<Range<usize>> {
    let title = &lorom_header(rom)?[..21];
    let title = std::str::from_utf8(title).ok()?.trim_end();
    Some(match title {
        "YOSHI'S ISLAND" => 0x7C00..0x8000,
        "KIRBY SUPER DELUXE" => 0x1F00..0x2000, // Kirby Super Star
        "SUPER MARIO RPG" => 0x0000..0x2000,
        "POWER RANGERS 4" => 0x0600..0x06E0, // Zeo - Battle Racers
        _ => return None,
    })
}

/// O cartucho tem Super FX ou SA-1? Neles a RAM do save também é a RAM de
/// trabalho do chip.
fn shares_ram(rom: &[u8]) -> bool {
    lorom_header(rom).is_some_and(|h| h[0x15] & 0x2F == 0x23 || matches!(h[0x16], 0x13..=0x1A))
}

/// Até este tamanho (64 kbit) a RAM do cartucho é só save. As maiores
/// costumam ser memória de trabalho também (a cidade do SimCity mora lá).
const SAVE_ONLY_MAX: usize = 0x2000;

/// Conferências seguidas com mudança até o jogo ser tratado como um que
/// usa a RAM do save de rascunho (10 s). Salvar de verdade não passa disso.
const BUSY_CHECKS: u32 = 5;
/// Com rascunho, de quantas em quantas conferências o arquivo é gravado (30 s).
const BUSY_EVERY: u32 = 15;
/// Com o lugar do save conhecido, de quanto em quanto tempo o resto é
/// gravado mesmo assim (5 min), por garantia.
const ZONE_EVERY: u32 = 150;

/// Decide quando a bateria vai para o disco. Save de verdade vai na
/// primeira conferência; rascunho do chip, que muda sem parar, não pode
/// regravar o cartão SD a cada 2 s.
pub struct SaveGate {
    zone: Option<Range<usize>>,
    /// A RAM do cartucho também é do chip (ver `shares_ram`).
    shared: bool,
    /// O que está no disco.
    disk: Option<Vec<u8>>,
    /// Como estava na última conferência.
    seen: Vec<u8>,
    /// Conferências seguidas em que mudou.
    streak: u32,
    /// Conferências desde a última gravação.
    since: u32,
}

impl SaveGate {
    pub fn new(rom: &[u8], disk: Option<Vec<u8>>) -> SaveGate {
        let seen = disk.clone().unwrap_or_default();
        SaveGate { zone: save_zone(rom), shared: shares_ram(rom), disk, seen, streak: 0, since: 0 }
    }

    /// Há algo que o disco não tem? (Ao sair do jogo, grava sempre que sim.)
    pub fn dirty(&self, now: &[u8]) -> bool {
        !now.is_empty() && self.disk.as_deref() != Some(now)
    }

    /// Chamado a cada `SAVE_CHECK_FRAMES`: é hora de gravar?
    pub fn check(&mut self, now: &[u8]) -> bool {
        self.since += 1;
        if self.seen != now {
            self.seen.clear();
            self.seen.extend_from_slice(now);
            self.streak += 1;
        } else {
            self.streak = 0;
        }
        if !self.dirty(now) {
            return false;
        }
        let Some(disk) = &self.disk else {
            return true;
        };
        match &self.zone {
            Some(z) if now.len() >= z.end && disk.len() == now.len() => {
                disk[z.clone()] != now[z.clone()] || self.since >= ZONE_EVERY
            }
            _ => self.streak < BUSY_CHECKS || self.since >= BUSY_EVERY,
        }
    }

    /// A bateria depois de carregar um estado salvo. O estado traz a RAM do
    /// cartucho de quando foi salvo; `now` é a de antes de carregar. O save
    /// do jogo não anda para trás: vale o de `now`, quando dá para separar o
    /// save da memória de trabalho. Quando não dá, a RAM do estado fica
    /// inteira, ou o jogo travaria com uma metade de cada instante.
    pub fn after_load(&self, now: &[u8], state: &[u8]) -> Vec<u8> {
        let mut out = state.to_vec();
        if now.len() == state.len() {
            match &self.zone {
                Some(z) if state.len() >= z.end => out[z.clone()].copy_from_slice(&now[z.clone()]),
                None if !self.shared && state.len() <= SAVE_ONLY_MAX => out.copy_from_slice(now),
                _ => {}
            }
        }
        out
    }

    /// Foi para o disco.
    pub fn written(&mut self, bytes: Vec<u8>) {
        self.disk = Some(bytes);
        self.since = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snes(kind: u8, copier: usize) -> Vec<u8> {
        let mut r = vec![0u8; copier + 0x8000];
        let h = &mut r[copier + 0x7FC0..];
        h[0x15] = 0x20;
        h[0x16] = kind;
        h[0x1C..0x20].copy_from_slice(&[0x34, 0x12, 0xCB, 0xED]);
        r
    }

    #[test]
    fn super_fx_without_battery_has_no_save() {
        // Star Fox (0x13), também com cabeçalho de copiador.
        assert!(!has_battery(&snes(0x13, 0)));
        assert!(!has_battery(&snes(0x14, 512)));
        // Yoshi's Island (0x15) e um cartucho comum com bateria (0x02).
        assert!(has_battery(&snes(0x15, 0)));
        assert!(has_battery(&snes(0x02, 0)));
        // Na dúvida, guarda: checksum que não fecha, ROM curta.
        let mut bad = snes(0x13, 0);
        bad[0x7FDC] = 0;
        assert!(has_battery(&bad));
        assert!(has_battery(&[0; 16]));
    }

    fn titled(title: &str, map: u8) -> Vec<u8> {
        let mut r = snes(0x35, 0);
        r[0x7FC0..0x7FD5].fill(b' ');
        r[0x7FC0..0x7FC0 + title.len()].copy_from_slice(title.as_bytes());
        r[0x7FD5] = map;
        r
    }

    /// Roda `n` conferências; `step` mexe na RAM. Devolve em quais gravou.
    fn drive(g: &mut SaveGate, ram: &mut [u8], n: usize, mut step: impl FnMut(usize, &mut [u8])) -> Vec<usize> {
        (0..n)
            .filter(|&i| {
                step(i, ram);
                let w = g.check(ram);
                if w {
                    g.written(ram.to_vec());
                }
                w
            })
            .collect()
    }

    #[test]
    fn known_zone_saves_at_once_and_ignores_scratch() {
        let mut ram = vec![0u8; 0x8000];
        let mut g = SaveGate::new(&titled("YOSHI'S ISLAND", 0x20), Some(ram.clone()));
        let w = drive(&mut g, &mut ram, 100, |i, r| {
            r[0x200] = i as u8 + 1; // rascunho, sempre
            if i == 40 {
                r[0x7C10] = 9; // salvou
            }
        });
        assert_eq!(w, [40]);
        // O rascunho ainda conta como pendente para a gravação da saída.
        assert!(g.dirty(&ram));
        // Por garantia, de 5 em 5 min vai tudo.
        let w = drive(&mut g, &mut ram, 300, |i, r| r[0x200] = i as u8);
        assert_eq!(w.len(), 2);
    }

    #[test]
    fn sa1_games_have_their_zone() {
        for (t, z) in [("KIRBY SUPER DELUXE", 0x1F00..0x2000), ("SUPER MARIO RPG", 0..0x2000), ("POWER RANGERS 4", 0x600..0x6E0)] {
            assert_eq!(save_zone(&titled(t, 0x23)), Some(z));
        }
        assert_eq!(save_zone(&titled("KIRBY'S DREAM LAND 3", 0x23)), None);
    }

    #[test]
    fn unknown_busy_game_is_limited_and_settles() {
        let mut ram = vec![0u8; 0x2000];
        let mut g = SaveGate::new(&titled("OUTRO", 0x23), Some(ram.clone()));
        // Muda sem parar por 10 min: antes eram 300 gravações.
        let w = drive(&mut g, &mut ram, 300, |i, r| r[i % 0x2000] ^= 0xFF);
        assert!(w.len() <= 4 + 300 / 15, "{}", w.len());
        assert!(w.windows(2).all(|p| p[1] - p[0] <= 15));
        // Parou de mudar com algo pendente: grava na conferência seguinte.
        ram[7] ^= 1;
        g.check(&ram);
        assert!(!g.dirty(&ram) || g.check(&ram));
    }

    #[test]
    fn ordinary_save_is_written_at_once() {
        let mut ram = vec![0u8; 0x800];
        // Sem arquivo ainda: a primeira conferência cria.
        let mut g = SaveGate::new(&[], None);
        let w = drive(&mut g, &mut ram, 50, |i, r| {
            if i == 20 || i == 21 || i == 40 {
                r[i] = 1;
            }
        });
        assert_eq!(w, [0, 20, 21, 40]);
        assert!(!g.dirty(&[]));
    }

    #[test]
    fn loading_a_state_keeps_the_newer_save() {
        let after = |rom: &[u8], len: usize| SaveGate::new(rom, None).after_load(&vec![1u8; len], &vec![2u8; len]);
        // Bateria comum: fica a de agora.
        assert!(after(&snes(0x02, 0), 0x2000).iter().all(|&b| b == 1));
        // RAM grande (SimCity) e chip sem lugar conhecido: a do estado, inteira.
        assert!(after(&snes(0x02, 0), 0x8000).iter().all(|&b| b == 2));
        assert!(after(&snes(0x13, 0), 0x2000).iter().all(|&b| b == 2));
        assert!(after(&titled("KIRBY'S DREAM LAND 3", 0x23), 0x2000).iter().all(|&b| b == 2));
        // Chip com lugar conhecido: só o save é o de agora.
        let r = after(&titled("YOSHI'S ISLAND", 0x20), 0x8000);
        assert_eq!((r[0x7BFF], r[0x7C00], r[0x7FFF]), (2, 1, 1));
        // Tamanhos que não batem: a do estado.
        assert_eq!(SaveGate::new(&[], None).after_load(&[1], &[2, 2]), [2, 2]);
    }

    #[test]
    fn failed_write_is_tried_again() {
        let mut ram = vec![0u8; 0x2000];
        let mut g = SaveGate::new(&titled("SUPER MARIO RPG", 0x23), Some(ram.clone()));
        ram[0x10] = 1;
        assert!(g.check(&ram));
        assert!(g.check(&ram)); // sem `written`: não gravou
    }

    #[test]
    fn cartridges_have_their_own_battery() {
        let p = save_path(Path::new("/s"), Console::Snes, Path::new("/j/snes/Zelda (USA).zip"));
        assert_eq!(p, PathBuf::from("/s/snes/Zelda (USA).srm"));
    }
}
