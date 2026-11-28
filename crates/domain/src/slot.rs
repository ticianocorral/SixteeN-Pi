//! O slot de cartucho: um cartão NFC no leitor é um cartucho no console.
//! Encostou, o cartucho entra e o jogo liga. Tirou, o jogo continua por 3 s
//! (o cartão pode ter só escorregado). Passado isso, a emulação pausa e a
//! tela pergunta: "Deseja fechar o jogo? Para continuar, reinsira o cartão."
//!
//! - o mesmo cartão volta: o jogo continua;
//! - outro cartão: o jogo atual fecha e o cartucho novo entra;
//! - a pessoa confirma o fechar no controle: salva e volta para "insira".
//!
//! A máquina de estados não sabe de relógio nem de tela: recebe eventos com
//! o instante em milissegundos e devolve o que o app deve fazer.

use std::path::PathBuf;

use crate::zaparoo::LaunchRequest;
use crate::Console;

/// Quanto tempo esperar o Core chamar o launcher depois do cartão encostar.
/// Passou disso, o cartão não tem jogo que o RetroMachine_OS conheça.
pub const READ_TIMEOUT_MS: u64 = 3_000;

/// Depois de tirar o cartão, quanto tempo o jogo segue rodando antes de
/// pausar e perguntar se é para fechar.
pub const REMOVE_CONFIRM_MS: u64 = 3_000;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Slot {
    #[default]
    Empty,
    /// Cartão no leitor, esperando o launcher.
    Reading { uid: String, since: u64 },
    /// Jogo rodando. `uid` é `None` quando o jogo veio sem cartão (pela API
    /// ou pelo app do Zaparoo no celular).
    Playing { uid: Option<String>, console: Console, game: PathBuf },
    /// Cartão saiu, o jogo ainda roda, contando os 3 s.
    Removed { uid: String, console: Console, game: PathBuf, at: u64 },
    /// Jogo pausado com a pergunta na tela, esperando o cartão voltar,
    /// outro cartão ou a confirmação de fechar.
    Confirming { uid: String, console: Console, game: PathBuf },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlotAction {
    Nothing,
    /// Animação do cartucho entrando.
    ShowInserting,
    /// Liga o jogo.
    Boot { console: Console, game: PathBuf },
    /// Pausa a emulação e mostra "Deseja fechar o jogo? Para continuar,
    /// reinsira o cartão."
    AskClose,
    /// O mesmo cartão voltou com a pergunta na tela: some a pergunta e o
    /// jogo continua.
    Resume,
    /// Fecha o jogo e volta para "insira um cartucho". O progresso é só o da
    /// bateria/memory card, que já vai para o disco quando muda.
    Eject,
    /// Fecha o jogo atual e já mostra o cartucho novo entrando.
    CloseAndInsert,
    /// Cartão sem jogo conhecido: "Cartucho não reconhecido".
    Unrecognized,
}

impl Slot {
    pub fn token_added(&mut self, uid: &str, now: u64) -> SlotAction {
        match std::mem::take(self) {
            // O cartão voltou antes dos 3 s: nada aconteceu.
            Slot::Removed { uid: old, console, game, .. } if old == uid => {
                *self = Slot::Playing { uid: Some(old), console, game };
                SlotAction::Nothing
            }
            Slot::Confirming { uid: old, console, game } if old == uid => {
                *self = Slot::Playing { uid: Some(old), console, game };
                SlotAction::Resume
            }
            // Outro cartão no lugar do que saiu: fecha o atual e insere.
            Slot::Removed { .. } | Slot::Confirming { .. } => {
                *self = Slot::Reading { uid: uid.to_string(), since: now };
                SlotAction::CloseAndInsert
            }
            Slot::Playing { uid: old, console, game } => {
                // Com o jogo rodando e o cartão no leitor, outro cartão não
                // faz nada: um console tem um slot só.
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
            Slot::Removed { .. } | Slot::Confirming { .. } | Slot::Empty => None,
        };
        *self = Slot::Playing { uid, console: req.console, game: req.path.clone() };
        SlotAction::Boot { console: req.console, game: req.path }
    }

    pub fn token_removed(&mut self, now: u64) -> SlotAction {
        match std::mem::take(self) {
            Slot::Playing { uid: Some(uid), console, game } => {
                *self = Slot::Removed { uid, console, game, at: now };
                SlotAction::Nothing
            }
            // Cartão tirado antes do jogo ligar.
            Slot::Reading { .. } | Slot::Empty => SlotAction::Nothing,
            // Jogo que veio sem cartão não depende de cartão; os outros
            // estados já estão sem cartão.
            s => {
                *self = s;
                SlotAction::Nothing
            }
        }
    }

    /// A pessoa confirmou "fechar" no controle, com a pergunta na tela.
    pub fn confirm_close(&mut self) -> SlotAction {
        if matches!(self, Slot::Confirming { .. }) {
            *self = Slot::Empty;
            SlotAction::Eject
        } else {
            SlotAction::Nothing
        }
    }

    /// Chamado a cada quadro com o instante atual.
    pub fn tick(&mut self, now: u64) -> SlotAction {
        match std::mem::take(self) {
            Slot::Reading { since, .. } if now.saturating_sub(since) >= READ_TIMEOUT_MS => {
                SlotAction::Unrecognized
            }
            Slot::Removed { uid, console, game, at } if now.saturating_sub(at) >= REMOVE_CONFIRM_MS => {
                *self = Slot::Confirming { uid, console, game };
                SlotAction::AskClose
            }
            s => {
                *self = s;
                SlotAction::Nothing
            }
        }
    }

    /// Emulação parada (pergunta na tela)?
    pub fn is_paused(&self) -> bool {
        matches!(self, Slot::Confirming { .. })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn smw() -> LaunchRequest {
        LaunchRequest { console: Console::Snes, path: PathBuf::from("/j/snes/smw.sfc") }
    }

    fn playing(uid: &str) -> Slot {
        let mut s = Slot::default();
        s.token_added(uid, 0);
        s.launch(smw());
        s
    }

    #[test]
    fn removal_keeps_running_for_3s_then_asks() {
        let mut s = playing("A");
        assert_eq!(s.token_removed(5_000), SlotAction::Nothing);
        assert!(!s.is_paused());
        assert_eq!(s.tick(5_000 + REMOVE_CONFIRM_MS - 1), SlotAction::Nothing);
        assert_eq!(s.tick(5_000 + REMOVE_CONFIRM_MS), SlotAction::AskClose);
        assert!(s.is_paused());
        // A pergunta fica na tela até alguém decidir.
        assert_eq!(s.tick(60_000), SlotAction::Nothing);
        assert!(s.is_paused());
    }

    #[test]
    fn same_card_back_before_3s_changes_nothing() {
        let mut s = playing("A");
        s.token_removed(1_000);
        assert_eq!(s.token_added("A", 2_500), SlotAction::Nothing);
        assert!(matches!(s, Slot::Playing { .. }));
        assert_eq!(s.tick(10_000), SlotAction::Nothing);
    }

    #[test]
    fn same_card_back_during_question_resumes() {
        let mut s = playing("A");
        s.token_removed(0);
        s.tick(REMOVE_CONFIRM_MS);
        assert_eq!(s.token_added("A", 9_000), SlotAction::Resume);
        assert!(matches!(s, Slot::Playing { uid: Some(ref u), .. } if u == "A"));
    }

    #[test]
    fn other_card_during_question_closes_and_inserts() {
        let mut s = playing("A");
        s.token_removed(0);
        s.tick(REMOVE_CONFIRM_MS);
        assert_eq!(s.token_added("B", 9_000), SlotAction::CloseAndInsert);
        assert!(matches!(s, Slot::Reading { ref uid, .. } if uid == "B"));
        assert!(matches!(s.launch(smw()), SlotAction::Boot { .. }));
    }

    #[test]
    fn other_card_before_3s_also_closes_and_inserts() {
        let mut s = playing("A");
        s.token_removed(0);
        assert_eq!(s.token_added("B", 1_000), SlotAction::CloseAndInsert);
    }

    #[test]
    fn confirming_close_ejects() {
        let mut s = playing("A");
        assert_eq!(s.confirm_close(), SlotAction::Nothing);
        s.token_removed(0);
        s.tick(REMOVE_CONFIRM_MS);
        assert_eq!(s.confirm_close(), SlotAction::Eject);
        assert_eq!(s, Slot::Empty);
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
        let mut s = playing("A");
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
