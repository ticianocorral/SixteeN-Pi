//! rcheevos embutido (v12.5.0), do PolystnX, copiado e adaptado para o
//! RetroMachine_OS.
//! - `client`: o `rc_client`, a integração que o RetroAchievements pede aos
//!   emuladores (login, carga do jogo, conquistas, leaderboards, rich
//!   presence, ping, reenvio), com a memória mapeada pelo `rc_libretro`.
//! - `hash`: o hash de disco do PSX no padrão do RA (`rc_hash_psx` com um
//!   cdreader próprio para CHD).
pub mod client;
pub mod hash;
pub mod sys;
