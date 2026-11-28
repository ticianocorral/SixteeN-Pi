//! Onde o progresso fica, igual ao console original. Não existe save state:
//! o jogo só guarda o que o próprio hardware guardava.
//!
//! - **Cartucho** (NES, SNES, Genesis): a bateria do cartucho (SRAM), um
//!   arquivo `.srm` por jogo, como cada cartucho tinha a sua.
//! - **PSX**: o memory card, um `.mcr` por jogo. Um jogo de vários discos
//!   (`.m3u`) usa o card do `.m3u`, então os discos dividem o mesmo card.

use std::path::{Path, PathBuf};

use crate::{Console, Media};

/// O arquivo de save de `rom` dentro de `save_dir`.
pub fn save_path(save_dir: &Path, console: Console, rom: &Path) -> PathBuf {
    let stem = rom.file_stem().and_then(|s| s.to_str()).unwrap_or("jogo");
    let ext = match console.media() {
        Media::Disc => "mcr",
        Media::Cartridge => "srm",
    };
    save_dir.join(console.dir_name()).join(format!("{stem}.{ext}"))
}

/// De quantos em quantos quadros o save é comparado com o que está no disco
/// (~2 s a 60 fps). Gravado só quando muda: no Pi a energia pode cair a
/// qualquer hora, então o save não pode esperar a saída do jogo.
pub const SAVE_CHECK_FRAMES: u32 = 120;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cartridges_have_their_own_battery() {
        let p = save_path(Path::new("/s"), Console::Snes, Path::new("/j/snes/Zelda (USA).zip"));
        assert_eq!(p, PathBuf::from("/s/snes/Zelda (USA).srm"));
        let p = save_path(Path::new("/s"), Console::Genesis, Path::new("/j/genesis/Phantasy Star IV.md"));
        assert_eq!(p, PathBuf::from("/s/genesis/Phantasy Star IV.srm"));
    }

    #[test]
    fn psx_has_one_memory_card_per_game() {
        let a = save_path(Path::new("/s"), Console::Psx, Path::new("/j/psx/Final Fantasy VII (USA).m3u"));
        let b = save_path(Path::new("/s"), Console::Psx, Path::new("/j/psx/Tekken 3 (USA).chd"));
        assert_eq!(a, PathBuf::from("/s/psx/Final Fantasy VII (USA).mcr"));
        assert_eq!(b, PathBuf::from("/s/psx/Tekken 3 (USA).mcr"));
    }
}
