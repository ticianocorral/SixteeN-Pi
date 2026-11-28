# RetroPlay_OS

Sistema de videogame para o Raspberry Pi 3 B+: NES, SNES, PSX e Genesis numa
TV de tubo simulada, com o sinal de cada console como era na época. Liga e
cai direto na lista de jogos. Projeto pessoal, sem fins comerciais.

O plano está em [`docs/plano.md`](docs/plano.md).

**Status:** Fase 1 em andamento. `retroplay` já liga o sistema: boot,
escolha do console, lista com capa e a mídia entrando antes do jogo. O jogo
roda core libretro no processo, sinal blargg da época (RF ou Composite AV),
bilinear e o tubo do SixteeN (curva, cantos arredondados, vinheta, brilho do
vidro), controles plug and play e saves como no console (bateria do
cartucho ou memory card, sem save state). Testado no Mac com snes9x
e pcsx_rearmed. Falta medir no Pi 3.

## Compilar

```bash
cargo build && cargo test
```

```bash
cargo run -- --jogos ~/jogos --cores ~/retroplay/cores --media ~/retroplay/media
```

Sem opções, usa `~/jogos` e `~/retroplay/{cores,saves,media}` (o layout do Pi).
`retroplay import` monta a pasta `media/` (capas, cartuchos, discos e
anos) a partir do SixteeN e do PolystnX instalados no Mac; `--limit 3` faz
só uma amostra. `retroplay list <pasta>` só lista o catálogo, e
`retroplay shot games tela.bmp --console snes` captura uma tela sem janela.

Rodar um jogo só:

```bash
cargo run -- play --core snes9x_libretro.dylib --rom "jogos/snes/Super Mario World (USA).zip"
```

Teclado: setas, Z = B, X = A, A = Y, S = X, Q/W = L/R, Enter = START,
Shift direito = SELECT. L+R+START+SELECT fecha o jogo. O save da bateria ou do memory card vai
para `saves/<console>/`.

## No Raspberry Pi

1. Grave o **Pi OS Lite 64-bit** com o Raspberry Pi Imager (hostname
   `retroplay`, SSH por chave, Wi-Fi).
2. No Mac: `scripts/build-pi.sh` (compila para aarch64 no Docker) e
   `scripts/deploy-pi.sh`.
3. No Pi, uma vez: `bash ~/retroplay/setup.sh` (pacotes, cores, pastas,
   720p) e reboot.
4. Copie ROMs para `~/jogos/<console>/` e a BIOS do PSX para `~/jogos/bios/`.
5. No Mac: `scripts/pi-play.sh snes "Star Fox (USA).zip"`.

A pasta de jogos tem uma subpasta por console: `nes/`, `snes/`, `psx/`,
`genesis/` (e `bios/` para o PSX). ROMs, BIOS e cores nunca vão para o
repositório.

## Família

Irmão do [SixteeN](../sixteen) (SNES) e do [PolystnX](../PolystnX) (PSX):
reaproveita deles o filtro blargg, os looks do tubo, as capas e as infos.
