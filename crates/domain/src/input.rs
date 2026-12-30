//! Estado do controle no formato do libretro, os atalhos dentro do jogo.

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
    // O controle do SNES não tem os gatilhos: só valem nos atalhos e nos
    // menus, e nunca chegam ao core.
    pub const L2: u16 = 1 << 12;
    pub const R2: u16 = 1 << 13;

    pub fn held(self, mask: u16) -> bool {
        self.0 & mask == mask
    }
}

/// L + R + START + SELECT juntos: fecha o jogo e volta para a lista.
pub const EXIT_COMBO: u16 = Joypad::L | Joypad::R | Joypad::START | Joypad::SELECT;

/// Verdadeiro quando os quatro botões do atalho estão apertados. Outros
/// botões apertados junto não atrapalham.
pub fn is_exit_combo(pad: Joypad) -> bool {
    pad.held(EXIT_COMBO)
}

/// L2 + R2 + SELECT: o menu de opções dentro do jogo. Quem está num
/// controle sem gatilhos abre o mesmo menu pela caixa "Sair do jogo?".
pub const MENU_COMBO: u16 = Joypad::L2 | Joypad::R2 | Joypad::SELECT;

pub fn is_menu_combo(pad: Joypad) -> bool {
    pad.held(MENU_COMBO)
}

/// R + SELECT segurados: reinicia o jogo (o botão RESET do console).
pub const RESET_COMBO: u16 = Joypad::R | Joypad::SELECT;
/// Quanto tempo segurar o `RESET_COMBO`.
pub const RESET_HOLD_S: f32 = 3.0;

/// Conta quanto tempo o R + SELECT ficam segurados e avisa uma vez ao
/// chegar em `RESET_HOLD_S`; só vale de novo depois de soltar. Com START ou
/// outro botão de ombro junto não conta: aí é outro atalho.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ResetHold {
    since: Option<f32>,
    fired: bool,
}

impl ResetHold {
    /// `now` em segundos. Verdadeiro no quadro em que o reset deve
    /// acontecer.
    pub fn update(&mut self, pad: Joypad, now: f32) -> bool {
        let held = pad.held(RESET_COMBO) && pad.0 & (Joypad::L | Joypad::L2 | Joypad::R2 | Joypad::START) == 0;
        if !held {
            *self = ResetHold::default();
            return false;
        }
        let since = *self.since.get_or_insert(now);
        if !self.fired && now - since >= RESET_HOLD_S {
            self.fired = true;
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reset_needs_three_seconds_and_a_release() {
        let mut r = ResetHold::default();
        let pad = Joypad(RESET_COMBO);
        assert!(!r.update(pad, 0.0));
        assert!(!r.update(pad, 2.9));
        assert!(r.update(pad, 3.0));
        // Uma vez só enquanto segura.
        assert!(!r.update(pad, 5.0));
        // Soltou e segurou de novo: conta do zero.
        assert!(!r.update(Joypad(0), 5.1));
        assert!(!r.update(pad, 5.2));
        assert!(r.update(pad, 8.2));
    }

    #[test]
    fn reset_ignores_the_exit_combo() {
        let mut r = ResetHold::default();
        let exit = Joypad(EXIT_COMBO);
        assert!(!r.update(exit, 0.0));
        assert!(!r.update(exit, 10.0));
    }

    #[test]
    fn menu_combo_is_not_a_reset() {
        assert!(is_menu_combo(Joypad(MENU_COMBO)));
        assert!(!is_menu_combo(Joypad(RESET_COMBO)));
        let mut r = ResetHold::default();
        let pad = Joypad(MENU_COMBO | Joypad::R);
        assert!(!r.update(pad, 0.0));
        assert!(!r.update(pad, 10.0));
    }

    #[test]
    fn needs_all_four() {
        assert!(is_exit_combo(Joypad(EXIT_COMBO)));
        assert!(is_exit_combo(Joypad(EXIT_COMBO | Joypad::A)));
        assert!(!is_exit_combo(Joypad(Joypad::START | Joypad::SELECT)));
        assert!(!is_exit_combo(Joypad(Joypad::L | Joypad::R | Joypad::START)));
    }
}
