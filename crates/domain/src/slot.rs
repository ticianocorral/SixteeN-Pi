//! O slot de cartucho: um cartão NFC no leitor é um cartucho no console.
//! Encostou, o cartucho entra e o jogo liga. Tirou, o jogo pausa e, se o
//! cartão não voltar logo, o RetroPlay_OS salva o estado e ejeta.
//!
//! A máquina de estados não sabe de relógio nem de tela: recebe eventos com
//! o instante em milissegundos e devolve o que o app deve fazer.

use std::path::PathBuf;

use crate::zaparoo::LaunchRequest;
use crate::Console;

/// Quanto tempo esperar o Core chamar o launcher depois do cartão encostar.
/// Passou disso, o cartão não tem jogo que o RetroPlay_OS conheça.
pub const READ_TIMEOUT_MS: u64 = 3_000;

/// Tolerância para o cartão escorregar e voltar sem ejetar o jogo.
pub const EXIT_GRACE_MS: u64 = 800;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Slot {
    #[default]
    Empty,
    /// Cartão no leitor, esperando o launcher.
    Reading { uid: String, since: u64 },
    /// Jogo rodando. `uid` é `None` quando o jogo veio sem cartão (pela API
    /// ou pelo app do Zaparoo no celular).
    Playing { uid: Option<String>, console: Console, game: PathBuf },
    /// Cartão saiu com o jogo rodando: jogo pausado, esperando o grace.
    Removed { uid: String, console: Console, game: PathBuf, at: u64 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlotAction {
    Nothing,
    /// Animação do cartucho entrando.
    ShowInserting,
    /// Liga o jogo (ou troca pelo novo, salvando o anterior).
    Boot { console: Console, game: PathBuf },
    /// Congela o jogo enquanto o cartão está fora.
    Pause,
    /// O mesmo cartão voltou a tempo.
    Resume,
    /// Salva o estado, desliga o jogo e volta para a tela inicial.
    Eject,
    /// Cartão sem jogo conhecido: "CARTUCHO NÃO RECONHECIDO".
    Unrecognized,
}

impl Slot {
    pub fn token_added(&mut self, uid: &str, now: u64) -> SlotAction {
        match std::mem::take(self) {
            Slot::Removed { uid: old, console, game, .. } if old == uid => {
                *self = Slot::Playing { uid: Some(old), console, game };
                SlotAction::Resume
            }
            // Outro cartão no lugar do que saiu: o jogo antigo sai agora.
            Slot::Removed { .. } => {
                *self = Slot::Reading { uid: uid.to_string(), since: now };
                SlotAction::Eject
            }
            Slot::Playing { uid: old, console, game } => {
                // Com o jogo rodando, outro cartão encostado não faz nada:
                // um console tem um slot só.
                *self = Slot::Playing { uid: old, console, game };
                SlotAction::Nothing
            }
            Slot::Empty | Slot::Reading { .. } => {
                *self = Slot::Reading { uid: uid.to_string(), since: now };
                SlotAction::ShowInserting
            }
        }
    }

    pub fn launch(&mut self, req: LaunchRequest) -> SlotAction {
        let uid = match std::mem::take(self) {
            Slot::Reading { uid, .. } => Some(uid),
            Slot::Playing { uid, .. } => uid,
            Slot::Removed { .. } | Slot::Empty => None,
        };
        *self = Slot::Playing { uid, console: req.console, game: req.path.clone() };
        SlotAction::Boot { console: req.console, game: req.path }
    }

    pub fn token_removed(&mut self, now: u64) -> SlotAction {
        match std::mem::take(self) {
            Slot::Playing { uid: Some(uid), console, game } => {
                *self = Slot::Removed { uid, console, game, at: now };
                SlotAction::Pause
            }
            // Jogo que veio sem cartão não depende de cartão.
            s @ Slot::Playing { uid: None, .. } => {
                *self = s;
                SlotAction::Nothing
            }
            // Cartão tirado antes do jogo ligar.
            Slot::Reading { .. } | Slot::Empty => SlotAction::Nothing,
            s @ Slot::Removed { .. } => {
                *self = s;
                SlotAction::Nothing
            }
        }
    }

    /// Chamado a cada quadro com o instante atual.
    pub fn tick(&mut self, now: u64) -> SlotAction {
        match self {
            Slot::Reading { since, .. } if now.saturating_sub(*since) >= READ_TIMEOUT_MS => {
                *self = Slot::Empty;
                SlotAction::Unrecognized
            }
            Slot::Removed { at, .. } if now.saturating_sub(*at) >= EXIT_GRACE_MS => {
                *self = Slot::Empty;
                SlotAction::Eject
            }
            _ => SlotAction::Nothing,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn smw() -> LaunchRequest {
        LaunchRequest { console: Console::Snes, path: PathBuf::from("/j/snes/smw.sfc") }
    }

    #[test]
    fn insert_play_remove_eject() {
        let mut s = Slot::default();
        assert_eq!(s.token_added("A", 0), SlotAction::ShowInserting);
        assert!(matches!(s.launch(smw()), SlotAction::Boot { .. }));
        assert_eq!(s.token_removed(5_000), SlotAction::Pause);
        assert_eq!(s.tick(5_000 + EXIT_GRACE_MS - 1), SlotAction::Nothing);
        assert_eq!(s.tick(5_000 + EXIT_GRACE_MS), SlotAction::Eject);
        assert_eq!(s, Slot::Empty);
    }

    #[test]
    fn card_wobble_resumes() {
        let mut s = Slot::default();
        s.token_added("A", 0);
        s.launch(smw());
        s.token_removed(1_000);
        assert_eq!(s.token_added("A", 1_300), SlotAction::Resume);
        assert!(matches!(s, Slot::Playing { .. }));
        assert_eq!(s.tick(10_000), SlotAction::Nothing);
    }

    #[test]
    fn other_card_ejects_then_reads() {
        let mut s = Slot::default();
        s.token_added("A", 0);
        s.launch(smw());
        s.token_removed(1_000);
        assert_eq!(s.token_added("B", 1_200), SlotAction::Eject);
        assert!(matches!(s, Slot::Reading { ref uid, .. } if uid == "B"));
    }

    #[test]
    fn unknown_card_times_out() {
        let mut s = Slot::default();
        s.token_added("A", 0);
        assert_eq!(s.tick(READ_TIMEOUT_MS), SlotAction::Unrecognized);
        assert_eq!(s, Slot::Empty);
    }

    #[test]
    fn second_card_while_playing_is_ignored() {
        let mut s = Slot::default();
        s.token_added("A", 0);
        s.launch(smw());
        assert_eq!(s.token_added("B", 100), SlotAction::Nothing);
        assert!(matches!(s, Slot::Playing { uid: Some(ref u), .. } if u == "A"));
    }

    #[test]
    fn cardless_launch_survives_removal() {
        let mut s = Slot::default();
        s.launch(smw());
        assert_eq!(s.token_removed(100), SlotAction::Nothing);
        assert_eq!(s.tick(10_000), SlotAction::Nothing);
    }
}
