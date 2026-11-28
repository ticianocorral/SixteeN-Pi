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
cargo run -- --jogos ~/dados/roms --cores ~/retroplay/cores --media ~/dados/assets
```

Sem opções, usa `~/dados/{roms,saves,assets,bios}` e `~/retroplay/cores` (o
layout do Pi).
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

### Com a .img pronta

1. No Mac: `scripts/build-img.sh` (baixe antes o Pi OS Lite 64-bit Bookworm
   `.img.xz` para `.cache/pios/`). Sai `target/img/retroplay-os-<data>.img.xz`:
   Pi OS Lite + binário + cores + serviço + Samba + splash, tudo do `setup.sh`.
2. Wi-Fi e SSH: na TV, em Opções → **Wi-Fi** (lista as redes; a senha se
   digita com o controle num teclado na tela), **SSH** (liga/desliga) e
   **Trocar a senha do SSH**. A senha padrão do usuário `retroplay` é
   `superpi`. Quem preferir deixar tudo pronto antes de gravar:
   `scripts/personalize-img.sh` no seu terminal (pergunta senha e Wi-Fi; o Pi
   aplica no primeiro boot e apaga o arquivo do cartão).
3. Grave com o Raspberry Pi Imager (Use custom) ou balenaEtcher, sem a
   personalização do Imager. Liga direto no RetroPlay_OS.
4. Copie as ROMs para `smb://retroplay.local/retroplay/roms/<console>/` e a
   BIOS do PSX para `bios/`. Depois: START → Reindexar jogos.

`ssh retroplay@retroplay.local` entra no sistema; `scripts/deploy-pi.sh`
atualiza só o binário.

### Na mão (Pi OS Lite já gravado)

1. Grave o **Pi OS Lite 64-bit** com o Raspberry Pi Imager (hostname
   `retroplay`, SSH, Wi-Fi).
2. No Mac: `scripts/build-pi.sh` (compila para aarch64 no Docker) e
   `scripts/deploy-pi.sh`.
3. No Pi, uma vez: `bash ~/retroplay/setup.sh` (pacotes, cores, pastas,
   720p) e reboot.
4. Copie ROMs para `~/dados/roms/<console>/` e a BIOS do PSX para `~/dados/bios/`.
5. No Mac: `scripts/pi-play.sh snes "Star Fox (USA).zip"`.

A pasta da rede (`smb://retroplay.local/retroplay`, no Pi `~/dados`) mostra
só quatro pastas: `roms/`, `saves/`, `assets/` e `bios/`. Em `roms/`,
`saves/` e `assets/` há uma subpasta por console (`nes/`, `snes/`, `psx/`,
`genesis/`). Em `assets/<console>/` ficam `cover/` (capa), `cart/` (foto do
cartucho ou do CD) e `infos/` (um `<rom>.txt` por jogo com `ano = 1991`),
sempre com o mesmo nome da ROM. O sistema (binário, cores, config) fica em
`~/retroplay`, fora da rede. ROMs, BIOS e cores nunca vão para o repositório.

## Família

Irmão do [SixteeN](../sixteen) (SNES) e do [PolystnX](../PolystnX) (PSX):
reaproveita deles o filtro blargg, os looks do tubo, as capas e as infos.
