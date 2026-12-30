//! O núcleo do SixteeN Pi que não depende de tela nem de emulador: o console,
//! que sinal de vídeo ele simula, como a pasta de ROMs vira a lista de jogos,
//! a config (`retroplay.cfg`), o atalho de sair do jogo, os estados e o
//! Zaparoo (cartões NFC como cartuchos).
//!
//! O plano completo está em `docs/plano.md`.

pub mod config;
pub mod console;
pub mod cover;
pub mod crt;
pub mod fsutil;
pub mod history;
pub mod import;
pub mod infodb;
pub mod info;
pub mod input;
pub mod library;
pub mod manual;
pub mod media;
pub mod osk;
pub mod saves;
pub mod sixt;
pub mod slot;
pub mod slots;
pub mod update;
pub mod wifi;
pub mod zaparoo;

pub use config::{AspectMode, Config};
pub use console::{Console, Signal};
pub use cover::fit_without_upscale;
pub use history::History;
pub use info::InfoTable;
pub use input::{is_exit_combo, is_menu_combo, Joypad, ResetHold};
pub use library::{scan, sixt_twin, Game, Library};
pub use osk::{Osk, OskKey};
pub use wifi::Network;
pub use media::{back_cover_path, cover_path, logo_path, media_art, Media, MediaArt};
pub use saves::{has_battery, save_path, SaveGate};
pub use slots::Slots;
pub use slot::{Slot, SlotAction};
pub use zaparoo::{LaunchRequest, ZapEvent};
