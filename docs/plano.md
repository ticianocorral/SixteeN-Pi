# Plano do RetroPlay_OS

> Versão visual, com as telas desenhadas:
> https://claude.ai/artifact/7d2h763Y85RpkF3V9Mu9pN

Um sistema de videogame para o **Raspberry Pi 3 B+**: liga, mostra o boot,
cai na tela de console, escolhe o jogo, joga no tubo. Sem menus de
configuração no caminho, sem tema para instalar.

## Decisões fechadas

| Assunto | Decisão |
| --- | --- |
| Consoles | NES, SNES, PSX, Genesis |
| Base | Pi OS Lite **64-bit** (Bookworm), sem desktop, um serviço systemd. 64-bit porque o Zaparoo Core para Linux só tem build x86-64 e ARM64 |
| Zaparoo | suportado sempre. **Modo Zaparoo** (`zaparoo_mode = on`) esconde as listas: só cartão NFC liga e desliga o jogo |
| App | um binário Rust, SDL3 em kmsdrm, cores libretro carregados no próprio processo (como SixteeN e PolystnX). Sem RetroArch, sem EmulationStation |
| Resolução | 1280×720 por padrão (`resolution` no `retroplay.cfg`) |
| Paleta | SNES USA: `#D9D7DF` gabinete, `#B0AEB8` tampa, `#6F6D79` grafite, `#2B2933` fundo, `#B6A9EE` lilás (X/Y, destaque), `#5644B8` roxo (A/B, seleção) |
| Ao jogar | só o jogo. Sem gabinete, cartucho ou estante |
| Proporção | 4:3 (960×720 com barras, padrão) ou esticado (1280×720), nas opções |
| Sair do jogo | **L + R + START + SELECT**: fecha o jogo e volta para a lista |
| Saves | **igual ao console original, sem save state**: bateria do cartucho (`saves/<console>/<rom>.srm`) ou memory card do PSX, um por jogo (`saves/psx/<rom>.mcr`). Gravado no disco assim que muda (checado a cada ~2 s, escrita atômica), porque no Pi a energia pode cair a qualquer hora |
| Filtro | bilinear em todos os cores (`ScaleMode::Linear`, igual aos apps) |
| Rede | liga/desliga nas opções: Wi-Fi + Samba (`smb://retroplay.local/jogos`) + SSH por chave, juntos |

### Sinal: a imagem da época

O filtro é o blargg (`snes_ntsc`, crate `ntsc` do SixteeN/PolystnX), rodando
na resolução original do jogo antes do bilinear e do tubo.

| Console | Sinal | Por quê |
| --- | --- | --- |
| NES | RF | o adaptador RF vinha na caixa |
| SNES | RF | o adaptador RF vinha na caixa (preset `Rf` do SixteeN) |
| Genesis | RF | o RF switch vinha na caixa, o cabo AV era vendido à parte |
| PSX | Composite AV | o cabo AV vinha na caixa (preset `Composite` do PolystnX) |

**Cantos arredondados = o tubo do SixteeN** (`crt.rs`): a imagem do jogo é
desenhada numa malha 32×32 com barril (`CRT_WARP = 0.06`). O meio das
bordas fica no lugar e os cantos são puxados 3% para dentro em cada eixo, o
que arredonda o canto e curva a imagem inteira. Os cantos escurecem pela
vinheta (`CRT_VIGNETTE = 0.22`), e o brilho do vidro (mancha, faixa e aro) vai
por cima. Mesma conta de `build_crt_mesh` e `build_glass_sheen` do SixteeN.
Vale para 4:3 e esticado. É só geometria (`render_geometry`), barata no Pi.

Por cima do sinal entram os `LookFx` e o `warp` dos apps (scanlines,
máscara, brilho, curvatura), portados para um fragment shader GLES 2.0.

### Cores libretro

| Console | Core | Formatos |
| --- | --- | --- |
| NES | `fceumm` | .nes .zip |
| SNES | `snes9x` (atual, não o 2010) | .sfc .smc .zip |
| Genesis | `picodrive` | .md .gen .smd .bin .zip |
| PSX | `pcsx_rearmed` | .chd, .m3u (multi-disco) |

### Logo

Os quatro botões do SNES americano em losango (X e Y em cima/esquerda em
lilás `#B6A9EE`, A e B direita/embaixo em roxo `#5644B8`), um para cada console,
e ao lado `retroplay` em Varela Round, cinza-claro `#D9D7DF`, com `OS`
espaçado em lilás embaixo. Sem slogan.

**Fonte única: Varela Round** (Google Fonts, licença OFL) no sistema
inteiro: boot, tela de console, lista de jogos, opções, "insira um cartucho"
e mensagens. Textos em caixa normal ("Escolha o console"), sem caixa-alta.
O arquivo `.ttf` vai embutido no binário (a OFL permite).

### Telas

1. **Boot**: linha do tubo abrindo, logo lilás/roxo, barra de carga. Um PNG
   vai para o framebuffer cedo e o app continua a animação dali.
2. **Console**: os consoles com jogos, lembra o último. START abre as opções.
3. **Jogos**: lista compacta ocupando **47%** da tela. Capa **dentro do
   shader** num quadro de **560×420**, sempre 1:1 (nunca ampliada: arte menor
   aparece no tamanho dela, centralizada). Embaixo: **só o ano**, e mais nada.
4. **Opções**: rede, tela do jogo (4:3/esticado), parear Bluetooth,
   reindexar, desligar.

### Capas e infos

Vêm do SixteeN (SNES) e do PolystnX (PSX). NES e Genesis usam o mesmo
script de coleta. Um script no Mac redimensiona cada capa (Lanczos) para
560×420 PNG. ROM → capa pelo nome canônico No-Intro, com fallback pelo nome
do arquivo.

### Zaparoo

O [Zaparoo Core](https://zaparoo.org/docs/core/) (ARM64) roda no Pi como
serviço de usuário (`systemctl --user ... zaparoo.service`) e cuida do
leitor (PN532 USB recomendado; ACR122U também), do ZapScript e dos mappings.
O RetroPlay_OS conversa com ele de dois jeitos:

1. **Launchers custom**: um `.toml` gerado pelo RetroPlay_OS
   (`zaparoo::launchers_toml`) com um `[[launchers.custom]]` por console
   (`RetroPlayNES`, `RetroPlaySNES`, `RetroPlayPSX`, `RetroPlayGenesis`), apontando para
   `jogos/<console>/` e com
   `execute = "retroplay-ctl launch [[system_id]] \"[[media_path]]\""`,
   `lifecycle = "background"`. O `retroplay-ctl` entrega o pedido ao app por um
   socket local e sai. O jogo roda dentro do app.
2. **API local** `ws://127.0.0.1:7497/api/v0.1` (JSON-RPC, sem auth no
   localhost, funciona com a rede desligada): `tokens.added` mostra o
   cartucho entrando, `tokens.removed` começa a contagem para a pergunta de
   fechar.

O RetroPlay_OS ejeta por conta própria em vez de usar o hold mode do Core, porque o
Core não salva antes de sair e não controla um launcher `background`.
O slot de cartucho (`slot.rs`) segue estas regras:

- cartão encosta → animação do cartucho entrando → launcher chega → jogo liga;
- nenhum launcher em 3 s → "Cartucho não reconhecido";
- cartão sai → o jogo **continua por 3 s** (o cartão pode só ter escorregado);
  voltou nesse tempo → nada acontece;
- passados os 3 s → **a emulação pausa** e a tela pergunta: "Deseja fechar o
  jogo? Para continuar, reinsira o cartão." A pergunta fica até alguém decidir:
  - o mesmo cartão volta → a pergunta some e o jogo continua;
  - **outro cartão** → o jogo atual fecha e o cartucho
    novo aparece entrando;
  - **A** no controle → fecha e volta para "Insira um cartucho";
- outro cartão encostado com o jogo rodando e o cartão no leitor → ignorado
  (um slot só);
- jogo lançado sem cartão (app do Zaparoo no celular) → não ejeta ao tirar
  cartão.

**A mídia que entra** (`media.rs`): quando o cartão é lido, a tela de
inserção mostra a mídia física do jogo entrando. Para cartucho, só o
cartucho descendo no slot da tela "Insira um cartucho" (o mesmo desenho), sem
desenhar o console inteiro. O cartucho de SNES entra 50% no slot; NES e
Genesis entram 40%. O CD do PSX desce girando e assenta, com o texto embaixo
do disco.

**A animação de entrada roda sempre**, em todo jogo que liga: pelo cartão no
modo Zaparoo e também escolhendo pela lista no modo normal. Não tem opção
de pular.

| Console | Mídia | Arte | Tamanho (720p, 1:1) |
| --- | --- | --- | --- |
| SNES | cartucho desce no slot | foto do SixteeN, `assets/cartridge/<rom>.png` (172 jogos) | 384×246 |
| PSX | CD desce girando e assenta | foto do PolystnX, `assets/disc/<rom>.png` | 324×324 |
| NES | cartucho cinza | genérico com a capa como etiqueta | 384×246 |
| Genesis | cartucho preto | genérico com a capa como etiqueta | 384×246 |

No Pi a arte fica em `media/<console>/cartridge|disc|cover/<nome da rom>.png`,
casada pelo nome do arquivo da ROM, como no SixteeN. Sem foto, a mídia é
genérica, com a capa como etiqueta. Sem capa, só com o nome do jogo. O script de
importação reduz as fotos para o tamanho exato, sem nunca ampliar.

Cartões são gravados pelo app do Zaparoo no celular, com ZapScript como
`@SNES/Super Mario World`, `@Genesis/Sonic the Hedgehog` ou
`**launch.random:NES`. IDs de sistema: `NES`, `SNES`, `PSX`, `Genesis`.

**Modo Zaparoo** (`zaparoo_mode = on`, nas opções):

- sem tela de console e sem lista de jogos: depois do boot vem
  "INSIRA UM CARTUCHO";
- L+R+START+SELECT desligado: o jogo só sai tirando o cartão;
- segurar START+SELECT por 5 s na tela "insira um cartucho" abre as opções
  (para sair do modo ou ligar a rede).

### Controles

USB com hotplug via SDL GameController + `gamecontrollerdb`. Bluetooth:
agente BlueZ sem PIN, pareamento pelas opções, reconecta sozinho. P1 é o
primeiro controle que aperta um botão.

## Fases

- **Fase 0, provar o Pi**: SDL3 kmsdrm em 720p, blargg + bilinear + tubo a
  60 fps, `snes9x` atual com Star Fox e Yoshi's Island, SSH + Samba no ar.
  - [x] `retroplay play`: core no processo, blargg por console, bilinear,
    tubo do SixteeN, 4:3/esticado, controles, bateria/memory card, saída por
    L+R+START+SELECT. Testado no Mac (snes9x 1.63, PCSX-ReARMed r26).
  - [x] Build aarch64 no Docker (Bookworm arm64, SDL3 estático com kmsdrm),
    `setup.sh`, `deploy-pi.sh` e `pi-play.sh`.
  - [ ] Medir fps no Pi 3 B+ (Star Fox, Yoshi's Island, Crash Warped).
  - [ ] Scanlines e máscara dos `LookFx` (o RF do SixteeN não usa; o
    Composite usa scanlines 0,12).
  - [ ] Samba.
- **Fase 1, caminho feliz**: console, lista e jogo na paleta SNES, capas de
  SNES e PSX, atalho de saída, 4:3/esticado.
  - [x] `retroplay` liga o sistema: boot com o logo B → escolha do console →
    lista (47%, capa 560×420 1:1, ano embaixo) → mídia entrando
    (foto do cartucho no slot, CD girando, genérico com a capa) → jogo →
    L+R+START+SELECT volta para a lista. Telas em 1280×720 passando pelo
    tubo, Varela Round embutida, paleta SNES USA. Cima/baixo com repetição,
    esquerda/direita pula página, L/R pula letra, B volta.
  - [x] `retroplay shot <tela>`: captura sem janela para conferir as telas.
  - [x] Fotos dos consoles na escolha (`media/consoles/<console>.png`), domínio
    público do Evan-Amos, recortadas com `cargo run --example console_art`.
  - [x] `retroplay import` (no Mac): capas (560×420) e cartuchos (384×246)
    do SixteeN, capas e discos (324×324) do PolystnX, `infos.tsv` com o ano
    das tabelas `infos_data.txt`. Casa pelo nome No-Intro, pelo nome
    normalizado e, no SNES, pelo CRC32. Só refaz o que mudou. `--limit N`
    faz uma amostra só com jogos que têm arte. O `deploy-pi.sh` manda a
    pasta `media/` para o Pi.
  - [ ] NES e Genesis: ainda sem fonte de capas e anos (só cartucho genérico).
  - [ ] Testar o caminho inteiro com controle (só testado por captura).
- **Fase 2, imagem do sistema**: Pi OS Lite enxuto, serviço systemd, tela de
  opções com a rede, boot screen em duas etapas, `.img` pronta.
- **Fase 3, acabamento**: pareamento BT pela TV, capas de NES e Genesis,
  nome final, logo e jingle.
- **Fase 4, Zaparoo**: Core ARM64 como serviço, launchers custom,
  `retroplay-ctl`, cliente da API, tela "insira um cartucho" e o modo Zaparoo.

## Riscos (Zaparoo)

- O payload de `tokens.removed` não está documentado; o RetroPlay_OS trata o `uid`
  como opcional.
- `pcsx_rearmed` no aarch64 precisa ser confirmado a 60 fps na Fase 0
  (o plano antes era ARMv7).

## Riscos

- `snes9x` atual com SuperFX/SA-1 no Pi 3 a 60 fps, com o blargg ligado.
  É o primeiro teste da Fase 0.
- `pcsx_rearmed` precisa da BIOS do usuário em `jogos/bios/`.
