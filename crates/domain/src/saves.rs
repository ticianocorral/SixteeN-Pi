//! Onde o progresso fica, igual ao console original. Não existe save state:
//! o jogo só guarda o que o próprio hardware guardava.
//!
//! - **Cartucho** (SNES, NES, Mega Drive, Game Boy): a bateria do cartucho
//!   (SRAM), um arquivo `.srm` por jogo, como cada cartucho tinha a sua.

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
pub fn has_battery(console: Console, rom: &[u8]) -> bool {
    if console != Console::Snes {
        return true;
    }
    // Alguns dumps têm 512 bytes de cabeçalho do copiador na frente.
    let rom = if rom.len() % 1024 == 512 { &rom[512..] } else { rom };
    // Super FX é sempre LoROM: o cabeçalho fica em 0x7FC0.
    let Some(h) = rom.get(0x7FC0..0x7FE0) else {
        return true;
    };
    let word = |i: usize| u16::from_le_bytes([h[i], h[i + 1]]);
    let valid = word(0x1C) ^ word(0x1E) == 0xFFFF && h[0x15] & 0x2F == 0x20;
    // Tipo do cartucho: 0x13 e 0x14 são Super FX sem bateria; 0x15 e 0x1A, com.
    !(valid && matches!(h[0x16], 0x13 | 0x14))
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
        assert!(!has_battery(Console::Snes, &snes(0x13, 0)));
        assert!(!has_battery(Console::Snes, &snes(0x14, 512)));
        // Yoshi's Island (0x15) e um cartucho comum com bateria (0x02).
        assert!(has_battery(Console::Snes, &snes(0x15, 0)));
        assert!(has_battery(Console::Snes, &snes(0x02, 0)));
        // Na dúvida, guarda: checksum que não fecha, ROM curta, outro console.
        let mut bad = snes(0x13, 0);
        bad[0x7FDC] = 0;
        assert!(has_battery(Console::Snes, &bad));
        assert!(has_battery(Console::Snes, &[0; 16]));
        assert!(has_battery(Console::Nes, &snes(0x13, 0)));
    }

    #[test]
    fn cartridges_have_their_own_battery() {
        let p = save_path(Path::new("/s"), Console::Snes, Path::new("/j/snes/Zelda (USA).zip"));
        assert_eq!(p, PathBuf::from("/s/snes/Zelda (USA).srm"));
        let p = save_path(Path::new("/s"), Console::Genesis, Path::new("/j/genesis/Phantasy Star IV.md"));
        assert_eq!(p, PathBuf::from("/s/genesis/Phantasy Star IV.srm"));
        let p = save_path(Path::new("/s"), Console::Gb, Path::new("/j/gameboy/Tetris (World).gb"));
        assert_eq!(p, PathBuf::from("/s/gameboy/Tetris (World).srm"));
    }
}
