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

#[cfg(test)]
mod tests {
    use super::*;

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
