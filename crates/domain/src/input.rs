//! Estado do controle no formato do libretro e o atalho de sair do jogo.

/// Botões do joypad como bits, na numeração do libretro
/// (`RETRO_DEVICE_ID_JOYPAD_*`), para casar direto com os cores.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Joypad(pub u16);

impl Joypad {
    pub const B: u16 = 1 << 0;
    pub const Y: u16 = 1 << 1;
    pub const SELECT: u16 = 1 << 2;
    pub const START: u16 = 1 << 3;
    pub const UP: u16 = 1 << 4;
    pub const DOWN: u16 = 1 << 5;
    pub const LEFT: u16 = 1 << 6;
    pub const RIGHT: u16 = 1 << 7;
    pub const A: u16 = 1 << 8;
    pub const X: u16 = 1 << 9;
    pub const L: u16 = 1 << 10;
    pub const R: u16 = 1 << 11;

    pub fn held(self, mask: u16) -> bool {
        self.0 & mask == mask
    }
}

/// L + R + START + SELECT juntos: salva o estado e volta para a lista.
pub const EXIT_COMBO: u16 = Joypad::L | Joypad::R | Joypad::START | Joypad::SELECT;

/// Verdadeiro quando os quatro botões do atalho estão apertados. Outros
/// botões apertados junto não atrapalham.
pub fn is_exit_combo(pad: Joypad) -> bool {
    pad.held(EXIT_COMBO)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn needs_all_four() {
        assert!(is_exit_combo(Joypad(EXIT_COMBO)));
        assert!(is_exit_combo(Joypad(EXIT_COMBO | Joypad::A)));
        assert!(!is_exit_combo(Joypad(Joypad::START | Joypad::SELECT)));
        assert!(!is_exit_combo(Joypad(Joypad::L | Joypad::R | Joypad::START)));
    }
}
