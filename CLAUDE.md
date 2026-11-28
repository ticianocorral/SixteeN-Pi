# RetroMachine_OS

Sistema de videogame para Raspberry Pi 3 B+ (Pi OS Lite, um binário Rust em
SDL3 kmsdrm com cores libretro no processo). As decisões estão em
`docs/plano.md`. Não as mude sem pedir.

- Workspace Rust: `crates/domain` (sem SDL e sem libretro, tudo testável no
  Mac) e `crates/app` (o binário `retroplay`).
- Código vindo do SixteeN (`../sixteen`) e do PolystnX (`../PolystnX`):
  copie o crate e adapte, sem dependência por path para fora do repo.
- Alvo: aarch64, Pi OS Lite 64-bit (Pi 3 B+, VideoCore IV, GLES 2.0). 64-bit
  porque o Zaparoo Core para Linux só sai em x86-64 e ARM64. Tudo precisa rodar a 60 fps
  em 1280×720.
- Nunca commitar ROMs, BIOS, cores ou saves.
- Rode `cargo test` e `cargo clippy` antes de dar algo como pronto.
- Zaparoo: o Core roda como serviço; o RetroMachine_OS usa a API local
  (`ws://127.0.0.1:7497/api/v0.1`) e launchers custom. Veja `crates/domain/src/zaparoo.rs`.
- Versão em semver no `Cargo.toml` do workspace; toda mudança que vai para
  o Pi atualiza o `CHANGELOG.md` (MAJOR quebra o cartão, MINOR coisa nova,
  PATCH correção). A atualização pela rede compara essa versão.
