//! Estado do controle no formato do libretro, o atalho de sair do jogo e a
//! caixa que confirma a saída.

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

/// L + R + START + SELECT juntos: fecha o jogo e volta para a lista.
pub const EXIT_COMBO: u16 = Joypad::L | Joypad::R | Joypad::START | Joypad::SELECT;

/// Verdadeiro quando os quatro botões do atalho estão apertados. Outros
/// botões apertados junto não atrapalham.
pub fn is_exit_combo(pad: Joypad) -> bool {
    pad.held(EXIT_COMBO)
}

/// R + SELECT segurados: reinicia o jogo (o botão RESET do console).
pub const RESET_COMBO: u16 = Joypad::R | Joypad::SELECT;
/// Quanto tempo segurar o `RESET_COMBO`.
pub const RESET_HOLD_S: f32 = 3.0;

/// Conta quanto tempo o R + SELECT ficam segurados e avisa uma vez ao
/// chegar em `RESET_HOLD_S`; só vale de novo depois de soltar. Com L ou
/// START junto não conta: aí é o atalho de sair (L+R+START+SELECT).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ResetHold {
    since: Option<f32>,
    fired: bool,
}

impl ResetHold {
    /// `now` em segundos. Verdadeiro no quadro em que o reset deve
    /// acontecer.
    pub fn update(&mut self, pad: Joypad, now: f32) -> bool {
        let held = pad.held(RESET_COMBO) && pad.0 & (Joypad::L | Joypad::START) == 0;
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

/// O que a caixa "Sair do jogo?" decidiu neste quadro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptStep {
    /// Continua aberta.
    Stay,
    /// Fecha a caixa e volta ao jogo.
    Resume,
    /// Fecha o jogo.
    Exit,
}

/// A caixa "Sair do jogo?" com os botões Continuar e Sair. Abre com
/// Continuar escolhido; o direcional troca, A confirma, B continua. Só
/// conta botão que acabou de ser apertado: o que já estava apertado quando
/// a caixa abriu (o atalho) não decide nada.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExitPrompt {
    /// O botão "Sair" está escolhido.
    pub exit: bool,
    prev: u16,
}

impl ExitPrompt {
    pub fn open(pad: Joypad) -> Self {
        ExitPrompt { exit: false, prev: pad.0 }
    }

    pub fn step(&mut self, pad: Joypad) -> PromptStep {
        let pressed = pad.0 & !self.prev;
        self.prev = pad.0;
        if pressed & Joypad::LEFT != 0 {
            self.exit = false;
        }
        if pressed & Joypad::RIGHT != 0 {
            self.exit = true;
        }
        if pressed & Joypad::B != 0 {
            return PromptStep::Resume;
        }
        if pressed & Joypad::A != 0 {
            return if self.exit { PromptStep::Exit } else { PromptStep::Resume };
        }
        PromptStep::Stay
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
    fn prompt_starts_on_continue_and_ignores_held_buttons() {
        let mut p = ExitPrompt::open(Joypad(EXIT_COMBO | Joypad::A));
        assert!(!p.exit);
        // A já estava apertado quando abriu: não confirma.
        assert_eq!(p.step(Joypad(EXIT_COMBO | Joypad::A)), PromptStep::Stay);
        assert_eq!(p.step(Joypad(0)), PromptStep::Stay);
        // A em Continuar: volta ao jogo.
        assert_eq!(p.step(Joypad(Joypad::A)), PromptStep::Resume);
    }

    #[test]
    fn prompt_right_then_a_exits_and_b_always_resumes() {
        let mut p = ExitPrompt::open(Joypad(0));
        assert_eq!(p.step(Joypad(Joypad::RIGHT)), PromptStep::Stay);
        assert!(p.exit);
        assert_eq!(p.step(Joypad(0)), PromptStep::Stay);
        assert_eq!(p.step(Joypad(Joypad::A)), PromptStep::Exit);

        let mut p = ExitPrompt::open(Joypad(0));
        p.step(Joypad(Joypad::RIGHT));
        p.step(Joypad(0));
        assert_eq!(p.step(Joypad(Joypad::B)), PromptStep::Resume);

        let mut p = ExitPrompt::open(Joypad(0));
        p.step(Joypad(Joypad::RIGHT));
        assert_eq!(p.step(Joypad(Joypad::LEFT)), PromptStep::Stay);
        assert!(!p.exit);
    }

    #[test]
    fn needs_all_four() {
        assert!(is_exit_combo(Joypad(EXIT_COMBO)));
        assert!(is_exit_combo(Joypad(EXIT_COMBO | Joypad::A)));
        assert!(!is_exit_combo(Joypad(Joypad::START | Joypad::SELECT)));
        assert!(!is_exit_combo(Joypad(Joypad::L | Joypad::R | Joypad::START)));
    }
}
