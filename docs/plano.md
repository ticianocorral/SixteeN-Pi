# Plano do RetroPlay_OS

> Versão visual, com as telas desenhadas:
> https://claude.ai/artifact/7d2h763Y85RpkF3V9Mu9pN

Um sistema de videogame para o **Raspberry Pi 3 B+**: liga, mostra o boot,
cai na tela de console, escolhe o jogo, joga no tubo. Sem menus de
configuração no caminho, sem tema para instalar.

## Onde estamos (28/11/2026)

| Fase | Estado |
| --- | --- |
| 0 · provar o Pi | **código pronto, falta o Pi**: jogo roda no Mac com sinal, tubo, controles e saves; binário aarch64 compila no Docker. Falta medir fps num Pi 3 B+ de verdade |
| 1 · caminho feliz | **pronta no Mac**: sistema liga, escolhe console, lista com capa e ano, mídia entrando, jogo, volta para a lista. Caminho do menu coberto por testes automáticos; falta jogar com controle na mão (junto com o Pi) |
| 2 · imagem do sistema | **em andamento**: tela de opções com Wi-Fi (teclado na tela) e SSH, rede liga/desliga, pasta da rede (roms, saves, assets, bios), serviço que liga no boot, splash, boot quieto e `.img` pronta para gravar (Pi OS Lite Bookworm + tudo instalado). Falta testar num Pi |
| 3 · acabamento | nome (**RetroPlay_OS**) e logo (**B**) decididos; resto não começou |
| 4 · Zaparoo | regras prontas e testadas no domínio (`zaparoo.rs`, `slot.rs`); falta ligar no app |

Testado só no Mac (snes9x 1.63 e PCSX-ReARMed r26) e por capturas de tela
(`retroplay shot`). Nada rodou num Raspberry Pi ainda.

**Commits até aqui**

1. Esqueleto: plano, domínio e Zaparoo.
2. Fase 0: `retroplay play`, build para o Pi, nome RetroPlay_OS.
3. Saves como no console, slot de 3 s, ajustes do plano.
4. Fase 1: o sistema liga, escolhe console, lista e insere a mídia.
5. Fotos dos consoles na tela de escolha.
6. Embaixo da capa, só o ano.
7. `retroplay import`: capas, cartuchos, discos e anos a partir dos apps.
8. Plano atualizado; cartucho centralizado.
9. Fase 1 fechada: testes automáticos do caminho do menu.
10. Fase 2: opções, FPS/temperatura, rede, Samba, serviço, splash.
11. `.img` pronta: `scripts/build-img.sh` + `scripts/personalize-img.sh`.
12. Wi-Fi e SSH pela TV: lista de redes, teclado na tela, senha do SSH.
13. Primeiro boot com tela de orientação; driver da GPU na imagem; curva da tela opcional.
14. Borda curva suavizada; pasta da rede só com roms/, saves/, assets/, bios/.
15. assets/<console>/ com cover/, cart/ e infos/ (um .txt por jogo).

**No Pi, onde fica cada coisa**

| O quê | Onde |
| --- | --- |
| **Pasta da rede** | `~/dados`, em `smb://retroplay.local/retroplay`: só `roms/`, `saves/`, `assets/`, `bios/` |
| ROMs | `~/dados/roms/<nes\|snes\|psx\|genesis>/` |
| BIOS do PSX | `~/dados/bios/` |
| Saves | `~/dados/saves/<console>/<rom>.srm` ou `.mcr` |
| Artes e anos | `~/dados/assets/<console>/cover/` (capa), `cart/` (cartucho ou CD), `infos/<rom>.txt` (`ano = 1991`); fotos dos consoles em `assets/consoles/` |
| Binário, config | `~/retroplay/retroplay`, `~/retroplay/retroplay.cfg` (fora da rede) |
| Cores | `~/retroplay/cores/<core>_libretro.so` (baixados pelo `setup.sh`) |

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
| Rede | liga/desliga nas opções: Wi-Fi + Samba (`smb://retroplay.local/retroplay`: roms, saves, assets, bios) + SSH por chave, juntos, pelo `/usr/local/bin/retroplay-net on\|off` (sudo liberado só para ele, para desligar e para reiniciar o serviço). A pasta de jogos é aberta sem senha só para a rede local (10.x, 172.16-31.x, 192.168.x) |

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

O `warp` já está no tubo. As scanlines e a máscara dos `LookFx` ainda não:
o RF do SixteeN não usa nenhuma, e o Composite do PSX usa scanlines 0,12
(pendente na Fase 0). As telas do sistema passam pelo mesmo tubo do jogo.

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

Todas desenhadas numa tela lógica de 1280×720 (`paint.rs`, `menu.rs`) que
passa pelo tubo, como o jogo.

1. **Boot** *(feito)*: linha da TV abrindo, logo B, barra de carga, versão.
   *(Fase 2: um PNG no framebuffer logo no começo do boot do Linux.)*
2. **Console** *(feito)*: foto de cada console com jogos, nome e contagem;
   o escolhido ganha moldura lilás. Só aparece se houver mais de um console.
   Não lembra o último console nem o último jogo (decisão: sempre começa do
   primeiro). *(Fase 2: START abre as opções.)*
3. **Jogos** *(feito)*: lista compacta ocupando **47%** da tela, ~21 linhas,
   seleção roxa com borda lilás, nomes longos com reticências. Capa **dentro
   do tubo** num quadro de **560×420**, sempre 1:1 (nunca ampliada). Embaixo:
   **só o ano**. Cima/baixo com repetição, esquerda/direita pula página, L/R
   pula letra, A joga, B volta.
4. **Mídia entrando** *(feito)*: ver "A mídia que entra" abaixo; depois de
   ~2 s o jogo liga.
5. **Opções** *(feito)*: START na escolha do console ou na lista (abre até
   sem jogo nenhum, para ligar a rede e copiar ROMs). Linhas: **Rede**
   (Wi-Fi + pasta de jogos + SSH), **Tela do jogo** (4:3 / esticada),
   **Mostrar FPS e temperatura**, **Modo Zaparoo**, **Reindexar jogos**,
   **Desligar** (pede A duas vezes). Grava o `retroplay.cfg` na hora. No topo,
   `retroplay.local · <IP>` ou "rede desligada". Parear Bluetooth fica para a
   Fase 3.

**FPS e temperatura** *(feito)*: opção `show_stats`. No jogo, texto pequeno
no canto de cima à esquerda: "60 fps · 52 °C" (temperatura do
`thermal_zone0` do Pi; fora do Pi, só o fps). Em 4:3 fica na barra preta da
esquerda; esticado, com um fundo escuro por cima da imagem.

### Capas e infos

`retroplay import` (roda no Mac, onde estão os apps) monta `media/`:

- SNES: capas e fotos de cartucho de `~/Library/Application Support/SixteeN/assets`;
  anos de `../sixteen/crates/domain/src/infos_data.txt` (por CRC32).
- PSX: capas e fotos de disco de `~/Library/Application Support/PolystnX/assets`;
  anos de `../PolystnX/crates/domain/src/infos_data.txt` (por serial).
- Cada arte sai no tamanho exato da tela (Lanczos, nunca ampliada): capa
  560×420, cartucho 384×246, disco 324×324. Anos em `<console>/infos/<rom>.txt` (`ano = 1991`).
- Casamento ROM → arte/ano: nome No-Intro exato, depois o nome normalizado
  (sem tags, "The" no lugar; `castlevaniasymphonyofthenight.chd` acha
  "Castlevania - Symphony of the Night"), e no SNES o CRC32 sem o cabeçalho
  de copiadora.
- `--limit N` faz uma amostra (até N jogos por console, só os com arte).
  Hoje a pasta tem a amostra: 3 de SNES e 2 de PSX.
- O `deploy-pi.sh` manda `media/` para o Pi. As fotos dos consoles (domínio
  público, Evan-Amos) vão junto, sem sobrescrever fotos do usuário.
- NES e Genesis ainda não têm fonte de capas nem de anos.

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

No Pi a arte fica em `~/dados/assets/<console>/cart|cover/<nome da rom>.png`,
casada pelo nome do arquivo da ROM, como no SixteeN. Sem foto, a mídia é
genérica, com a capa como etiqueta. Sem capa, só com o nome do jogo. O script de
importação reduz as fotos para o tamanho exato, sem nunca ampliar.

Cartões são gravados pelo app do Zaparoo no celular, com ZapScript como
`@SNES/Super Mario World`, `@Genesis/Sonic the Hedgehog` ou
`**launch.random:NES`. IDs de sistema: `NES`, `SNES`, `PSX`, `Genesis`.

**Modo Zaparoo** (`zaparoo_mode = on`, nas opções):

- sem tela de console e sem lista de jogos: depois do boot vem
  "Insira um cartucho";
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
    do SixteeN, capas e discos (324×324) do PolystnX, `infos/<rom>.txt` com o ano
    das tabelas `infos_data.txt`. Casa pelo nome No-Intro, pelo nome
    normalizado e, no SNES, pelo CRC32. Só refaz o que mudou. `--limit N`
    faz uma amostra só com jogos que têm arte. O `deploy-pi.sh` manda a
    pasta `media/` para o Pi.
  - [x] Saves como no console: bateria/memory card por jogo, sem save state.
  - [x] Testes automáticos do caminho do menu (`menu.rs`): boot, console,
    lista (página, repetição ao segurar, L/R por letra), mídia entrando,
    jogo ligando no fim da animação, volta para o mesmo jogo.
  - [ ] Jogar o caminho inteiro com controle na mão (junto com o teste no Pi).
  - Fora da Fase 1 por decisão: lembrar o último console/jogo (não vai ter);
    arte e anos de NES e Genesis (ficam para a Fase 3).
- **Fase 2, imagem do sistema**: Pi OS Lite enxuto, serviço systemd, tela de
  opções com a rede, boot screen em duas etapas, `.img` pronta.
  - [x] Tela de opções gravando o `retroplay.cfg` (com testes).
  - [x] FPS e temperatura no canto (opção).
  - [x] `retroplay-net`: Wi-Fi, Samba, mDNS e SSH juntos; a rede desligada
    nas opções continua desligada ao ligar o console.
  - [x] Samba: `[retroplay]` (a pasta `~/dados`) sem senha só na rede local; `avahi` para o
    `retroplay.local`.
  - [x] `retroplay.service`: liga no tty1 com kmsdrm, sem login, reinicia se
    cair. `getty@tty1` desligado.
  - [x] Boot em duas etapas: `retroplay-splash.service` escreve o boot do
    RetroPlay_OS (capturado no Mac pelo `deploy-pi.sh`) direto no
    `/dev/fb0` antes do `sysinit`; o app abre com `--from-splash` e continua
    do mesmo quadro. `cmdline.txt` com `quiet`, sem logo do Linux nem cursor.
  - [ ] Testar tudo isso num Pi de verdade.
  - [x] `.img` pronta para gravar: `scripts/build-img.sh` pega o Pi OS Lite
    64-bit Bookworm oficial, aumenta a partição e roda o mesmo `setup.sh` num
    chroot (Docker `--privileged`). Usuário `retroplay`, hostname
    `retroplay`, SSH ligado, sem o assistente de usuário. 579 MB compactada.
  - [x] Senha padrão do SSH `superpi` (usuário `retroplay`). Outra senha e
    o Wi-Fi antes de gravar: `scripts/personalize-img.sh` grava
    `/boot/firmware/retroplay.txt`; `retroplay-firstboot.service` aplica no
    primeiro boot e apaga o arquivo.
  - [x] Primeiro boot com orientação na TV: `retroplay-firstboot-init`
    (init= no `cmdline.txt`) escreve no `/dev/fb0` a tela "Preparando o
    RetroPlay_OS" com os primeiros passos e passa para o firstboot do Pi OS
    (chaves do SSH, ID do cartão, reinicia). Antes a TV ficava preta.
  - [x] Driver da GPU (`libgl1-mesa-dri`, vc4) na imagem: sem ele o SDL caía
    no renderer por software, sem bilinear e lento (o SNES pixelado do
    primeiro teste). O app avisa no log se cair no software.
  - [x] 720p no `cmdline.txt` (`video=HDMI-A-1:1280x720@60`): com o driver
    KMS o `hdmi_mode` do `config.txt` é ignorado. `splash` no cmdline para o
    firstboot não apagar o `quiet`.
  - [x] Opção "Curva da tela (TV de tubo)": desligada, sem barril nem cantos
    arredondados; o sinal da época continua (`crt_curve` no cfg).
  - [x] Wi-Fi e SSH pela TV (Opções): **Wi-Fi** lista as redes (sinal,
    cadeado, a atual marcada) e pede a senha num teclado na tela (direcional
    anda, A digita, B apaga, X troca aA#, START pronto); **SSH** liga e
    desliga só o SSH; **Trocar a senha do SSH**. O app chama
    `retroplay-net scan|connect|ssh|ssh-password` numa thread; senhas vão
    pela entrada padrão, nunca na linha de comando.
- **Fase 3, acabamento**: pareamento BT pela TV, capas de NES e Genesis,
  nome final, logo e jingle.
  - [x] Nome: **RetroPlay_OS**. Logo: **B** (botões do SNES + "retroplay").
  - [x] Fonte única Varela Round, textos em caixa normal.
  - [ ] Jingle do boot.
- **Fase 4, Zaparoo**: Core ARM64 como serviço, launchers custom,
  `retroplay-ctl`, cliente da API, tela "insira um cartucho" e o modo Zaparoo.
  - [x] Domínio: IDs de sistema, eventos da API, launchers `.toml`,
    protocolo do `retroplay-ctl`, slot com a regra dos 3 s e a pergunta de
    fechar, `zaparoo_mode` no config. Tudo com testes.
  - [ ] App: cliente WebSocket, socket do `retroplay-ctl`, telas "Insira um
    cartucho" e "Deseja fechar o jogo?", instalar o Core no `setup.sh`.

## Riscos

- `snes9x` atual com SuperFX/SA-1 no Pi 3 a 60 fps, com o blargg ligado.
  É o primeiro teste da Fase 0.
- `pcsx_rearmed` no aarch64 precisa ser confirmado a 60 fps (o plano antes
  era ARMv7, mudou por causa do Zaparoo).
- As telas do sistema desenham numa textura de 1280×720 e passam pelo tubo
  a cada quadro: medir o custo no VideoCore IV.
- `pcsx_rearmed` precisa da BIOS do usuário em `dados/bios/` (na rede: `bios/`).
- O payload de `tokens.removed` do Zaparoo não está documentado; o
  RetroPlay_OS trata o `uid` como opcional.
