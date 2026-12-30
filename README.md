# SixteeN Pi

<p align="center"><img src="assets/brand/sixteen-pi-logo.jpg" alt="SixteeN Pi, retroconsole system" width="640"></p>

Sistema de videogame para o Raspberry Pi 3 B+: SNES numa
TV de tubo simulada, com a imagem como era na época. Liga e
cai direto na lista de jogos. Projeto pessoal, sem fins comerciais. É o irmão do SixteeN para rodar no
Raspberry Pi (antes se chamava RetroMachine_OS).

O plano está em [`docs/plano.md`](docs/plano.md).

**Página e download:** <https://ticianocorral.github.io/SixteeN-Pi/>. A imagem pronta para o
cartão fica nas [versões](https://github.com/ticianocorral/SixteeN-Pi/releases).

**Status:** versão 1.0.0 (histórico no [`CHANGELOG.md`](CHANGELOG.md)).
O `retroplay` liga o sistema: boot, lista com capa, o manual do jogo em imagens
e a mídia entrando no slot do console antes do jogo, com o painel do console
ao lado no modo 4:3. O jogo roda um core libretro no processo, com bilinear
em duas passadas e a curva do tubo do SixteeN (cantos arredondados, vinheta,
brilho do vidro), controles plug and play e saves como no console (bateria
do cartucho). No jogo, L2+R2+SELECT abre as opções: estados salvos (4 por
jogo), screenshots (8 por jogo) e o manual. Cartões NFC pelo Zaparoo, pasta na rede
(Samba), atualização pela rede e watchdog do systemd.

## Compilar

```bash
cargo build && cargo test
```

```bash
cargo run -- --jogos ~/dados/roms --cores ~/retroplay/cores --media ~/dados/assets
```

Sem opções, usa `~/dados/{roms,saves,states,screenshots,assets,bios}` e `~/retroplay/cores` (o
layout do Pi).
`retroplay import` monta a pasta `media/` (capas, cartuchos e anos) a
partir do SixteeN instalado no Mac; `--limit 3` faz
só uma amostra. `retroplay list <pasta>` só lista o catálogo, e
`retroplay shot games tela.bmp` captura uma tela sem janela.

Rodar um jogo só:

```bash
cargo run -- play --core snes9x_libretro.dylib --rom "jogos/snes/Super Mario World (USA).zip"
```

Teclado: setas, Z = B, X = A, A = Y, S = X, Q/W = L/R, 1/2 = L2/R2, Enter = START,
Shift direito = SELECT. L+R+START+SELECT pergunta se fecha o jogo (a caixa também
leva às opções, para controles sem L2/R2). O save da bateria vai para
`saves/snes/`; estados e screenshots, para `states/<jogo>/` e `screenshots/<jogo>/`.

## No Raspberry Pi

### Com a .img pronta

1. No Mac: `scripts/build-img.sh` (baixe antes o Pi OS Lite 64-bit Bookworm
   `.img.xz` para `.cache/pios/`). Sai `target/img/sixteen-pi-<versão>.img.xz`:
   Pi OS Lite + binário + cores + serviço + Samba + splash, tudo do `setup.sh`.
2. Wi-Fi e SSH: na TV, em Configurações (SELECT) → **Wi-Fi** (lista as redes; a senha se
   digita com o controle num teclado na tela), **SSH** (liga/desliga) e
   **Trocar a senha do SSH**. A senha padrão do usuário `retroplay` é
   `superpi`. Quem preferir deixar tudo pronto antes de gravar:
   `scripts/personalize-img.sh` no seu terminal (pergunta senha e Wi-Fi; o Pi
   aplica no primeiro boot e apaga o arquivo do cartão).
3. Grave com o Raspberry Pi Imager (Use custom) ou balenaEtcher, sem a
   personalização do Imager. Liga direto no SixteeN Pi.
4. Copie as ROMs para `smb://sixteen-pi.local/sixteen-pi/roms/<console>/` Depois: SELECT → Reindexar jogos.

`ssh retroplay@sixteen-pi.local` entra no sistema; `scripts/deploy-pi.sh`
atualiza só o binário. Em Pis instalados antes da 1.13, o `deploy-pi.sh`
troca `retroplay.local` e a pasta `retroplay` por `sixteen-pi` (o usuário SSH
continua `retroplay`).

### Na mão (Pi OS Lite já gravado)

1. Grave o **Pi OS Lite 64-bit** com o Raspberry Pi Imager (hostname
   `sixteen-pi`, SSH, Wi-Fi).
2. No Mac: `scripts/build-pi.sh` e `scripts/build-cores.sh` (compilam para
   aarch64 no Docker) e `scripts/deploy-pi.sh`.
3. No Pi, uma vez: `bash ~/retroplay/setup.sh` (pacotes, cores, pastas,
   720p) e reboot.
4. Copie ROMs para `~/dados/roms/snes/`.
5. No Mac: `scripts/pi-play.sh "Star Fox (USA).zip"`.

A pasta da rede (`smb://sixteen-pi.local/sixteen-pi`, no Pi `~/dados`) mostra
só `roms/`, `saves/`, `states/`, `screenshots/`, `assets/` e `bios/`. Em
`roms/`, `saves/` e `assets/` os jogos ficam na subpasta `snes/`. Em `assets/snes/` ficam `cover/` (capa), `backcover/` (contracapa), `cart/` (foto do
cartucho) e `infos/` (um `<rom>.txt` por jogo com `ano = 1991`),
sempre com o mesmo nome da ROM. O sistema (binário, cores, config) fica em
`~/retroplay`, fora da rede. ROMs, BIOS e cores nunca vão para o repositório.

## Versão e atualização

Versão em [semver](https://semver.org/lang/pt-BR/) (`MAJOR.MINOR.PATCH`), no
`Cargo.toml` do workspace, com o histórico no [`CHANGELOG.md`](CHANGELOG.md).
Ela aparece no boot, em Configurações → Sobre e em Informações técnicas.

Atualização pela rede: com `update_url` no `retroplay.cfg` (pela pasta da
rede não, ele fica em `~/retroplay`; edite por SSH), o sistema procura uma
versão nova ao ligar, e Configurações → **Atualização** instala e reinicia.
O endereço aponta para um `manifest.json` gerado por:

```bash
scripts/release.sh
```

Ele compila o binário do Pi e cria em `target/release-pkg/` o pacote
`retroplay-X.Y.Z-aarch64.tar.gz` e o `manifest.json` (versão, endereço e
SHA-256). Hospede a pasta onde quiser; na rede local, do próprio Mac:

```bash
cd target/release-pkg && python3 -m http.server 8000
```

e no Pi: `update_url = http://<nome-do-mac>.local:8000/manifest.json`.

## Infos dos jogos

Ano, editora, região, nota (IGDB) e tempo para zerar (HowLongToBeat) vêm de
um banco **fixo no binário**: as tabelas do SixteeN,
em `crates/domain/data/`, casadas pelo nome da ROM. Para corrigir um
jogo, ponha `assets/snes/infos/<rom>.txt` na pasta da rede (vale por
cima do banco). Capas, cartuchos e logos dos jogos são do usuário:
`assets/snes/{cover,backcover,cart,logo}/<rom>.png`.

## Zaparoo (cartões NFC)

O [Zaparoo Core](https://zaparoo.org) vem instalado e liga sozinho. Conecte
um leitor NFC USB (PN532 ou ACR122U) e grave um cartão com o caminho do
jogo, por exemplo `SNES/Super Mario World (USA).zip`. Encostou o cartão: o
cartucho entra e o jogo liga. Tirou: 3 s depois o jogo pausa e pergunta se
é para fechar. O mesmo cartão continua, outro cartão troca de jogo e A fecha.

No **Modo Zaparoo** (configurações) não há listas, só "Insira um cartucho". Segurar
START+SELECT por 5 s abre as configurações.

## Família

Irmão do [SixteeN](../sixteen) (SNES):
reaproveita deles a curva do tubo, as capas e as infos.

## Licenças

O código é [MIT](LICENSE). A imagem para o cartão leva também o core libretro
e o Zaparoo Core, cada um com a sua licença; o snes9x só permite
uso não comercial, então ela não pode ser vendida. A lista está em
[`THIRD-PARTY-NOTICES.md`](THIRD-PARTY-NOTICES.md). ROMs, BIOS e capas não são
distribuídas aqui; as que aparecem nas capturas pertencem aos seus donos.
