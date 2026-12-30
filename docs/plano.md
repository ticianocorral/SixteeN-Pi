# Plano do SixteeN Pi

> Versão visual, com as telas desenhadas:
> https://claude.ai/artifact/7d2h763Y85RpkF3V9Mu9pN
>
> Mock navegável das telas da 1.0.0: [mock/telas.html](mock/telas.html)

Um sistema de videogame para o **Raspberry Pi 3 B+**: liga, mostra o boot,
cai na lista, escolhe o jogo, joga no tubo. Sem menus de
configuração no caminho, sem tema para instalar.


> **1.0.0 (30/12/2026) — primeira versão publicada, e a numeração recomeçou.**
> As versões até a 4.8.2, citadas abaixo, foram de desenvolvimento.
>
> **1.0.0 — os Extras saíram e o jogo ganhou opções.** O SixteeN Pi roda só
> Super Nintendo: sem NES, Mega Drive e Game Boy, sem a tela de console; do
> boot vai direto para a lista. No jogo, L2+R2+SELECT abre as opções do
> PolyStnX Pi, sem o memory card: estados salvos, screenshots e manual. Os
> temas também saíram: fica só o grafite com os botões do SNES americano. O
> console das telas passou a ser o do SixteeN do PC (`console_art.rs`). As
> seções abaixo que falam de outros consoles e de temas são o histórico.
>
> **4.0.0 — o RetroAchievements saiu** (crate `ra`, tela de login, painel e avisos de conquistas).
>
> **3.0.0 — o PSX saiu.** O SixteeN Pi não roda mais PlayStation: sem core
> `pcsx_rearmed`, sem BIOS, sem CD girando, sem memory card e sem a importação
> do PolystnX. Os extras são Game Boy, Mega Drive e NES. As seções abaixo que
> falam de PSX/CD são o histórico de como o projeto chegou aqui.

## Onde estamos (28/11/2026)

| Fase | Estado |
| --- | --- |
| 0 · provar o Pi | **código pronto, falta o Pi**: jogo roda no Mac com sinal, tubo, controles e saves; binário aarch64 compila no Docker. Falta medir fps num Pi 3 B+ de verdade |
| 1 · caminho feliz | **pronta no Mac**: sistema liga, escolhe console, lista com capa e ano, mídia entrando, jogo, volta para a lista. Caminho do menu coberto por testes automáticos; falta jogar com controle na mão (junto com o Pi) |
| 2 · imagem do sistema | **em andamento**: tela de opções com Wi-Fi (teclado na tela) e SSH, rede liga/desliga, pasta da rede (roms, saves, assets, bios), serviço que liga no boot, splash, boot quieto e `.img` pronta para gravar (Pi OS Lite Bookworm + tudo instalado). Falta testar num Pi |
| 3 · acabamento | nome **SixteeN Pi**, logo e tema grafite com os botões do SNES americano aplicados; falta o jingle e o BT |
| 4 · Zaparoo | **pronta no Mac**: app ligado ao Core (API + `retroplay-ctl`), "Insira um cartucho", pausa com "Deseja fechar o jogo?", troca de cartão, modo Zaparoo, Core 2.24.0 no `setup.sh`. Falta testar com leitor e cartão no Pi |

Testado só no Mac (snes9x 1.63 e PCSX-ReARMed r26) e por capturas de tela
(`retroplay shot`). Nada rodou num Raspberry Pi ainda.

**Commits até aqui**

1. Esqueleto: plano, domínio e Zaparoo.
2. Fase 0: `retroplay play`, build para o Pi, nome SixteeN Pi.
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
    Depois: nome SixteeN Pi, tema grafite (anos 90, padrão) e anos 80.
15. assets/<console>/ com cover/, cart/ e infos/ (um .txt por jogo).
16. Fase 4: Zaparoo ligado no app.

**No Pi, onde fica cada coisa**

| O quê | Onde |
| --- | --- |
| **Pasta da rede** | `~/dados`, em `smb://sixteen-pi.local/sixteen-pi`: só `roms/`, `saves/`, `states/`, `screenshots/`, `assets/`, `bios/` |
| ROMs | `~/dados/roms/snes/` |
| BIOS | `~/dados/bios/` (os cores atuais não pedem) |
| Saves | `~/dados/saves/snes/<rom>.srm` |
| Estados e screenshots | `~/dados/states/<rom>/<1 a 4>.state` (com `.jpg` e `.txt`) e `~/dados/screenshots/<rom>/<1 a 8>.jpg` |
| Artes e anos | `~/dados/assets/<console>/cover/` (capa), `cart/` (cartucho), `infos/<rom>.txt` (`ano = 1991`); fotos dos consoles em `assets/consoles/` |
| Binário, config | `~/retroplay/retroplay`, `~/retroplay/retroplay.cfg` (fora da rede) |
| Cores | `~/retroplay/cores/<core>_libretro.so` (baixados pelo `setup.sh`) |

## Decisões fechadas

| Assunto | Decisão |
| --- | --- |
| Consoles | **só SNES** (`snes9x`). Os Extras (NES, Genesis e Game Boy) saíram na 1.0.0 |
| Base | Pi OS Lite **64-bit** (Bookworm), sem desktop, um serviço systemd. 64-bit porque o Zaparoo Core para Linux só tem build x86-64 e ARM64 |
| Zaparoo | suportado sempre. **Modo Zaparoo** (`zaparoo_mode = on`) esconde as listas: só cartão NFC liga e desliga o jogo |
| App | um binário Rust, SDL3 em kmsdrm, cores libretro carregados no próprio processo (como SixteeN e PolystnX). Sem RetroArch, sem EmulationStation |
| Resolução | 1920×1080 por padrão desde a 4.8.0 (59 a 60 fps no Pi na abertura de Star Fox, Yoshi's Island e DKC2; falta medir jogando). O boot fica em 720p e o app troca ao abrir; TV sem 1080p a 60 Hz fica em 720p, e `resolution = 1280x720` no `retroplay.cfg` volta ao 720p. O painel do jogo sai no tamanho real, os menus seguem em 720p ampliados |
| Paleta | Grafite: fundo cinza chumbo sólido `#2F2F34` (até a 4.3, degradê `#3A3940`→`#1A191E`), texto `#E6E5EA`, cinza do console `#C9C8CE`, seleção `#4A4952`. Destaques nos botões do controle do SNES americano: A e B roxo `#5644B8` (botões de dica, barra da seleção), X e Y lilás `#B6A9EE` ("ligado", avisos) |
| Ao jogar | só o jogo. Sem gabinete, cartucho ou estante |
| Proporção | 4:3 (960×720 com barras, padrão) ou esticado (1280×720), nas opções |
| Conquistas | **nenhuma**: o RetroAchievements (crate `ra`, rcheevos, login nas opções, painel de conquistas, hardcore) saiu na 4.0.0 |
| Reset | **R + SELECT** segurados por 3 s reiniciam o jogo (o botão RESET do console), com o aviso "Jogo reiniciado" |
| Sair do jogo | **L + R + START + SELECT**: para o jogo e pergunta "Sair do jogo?" (Continuar, Opções, Sair; Continuar já escolhido; direcional troca, A confirma, B continua). Sair volta para a lista |
| Opções no jogo | **L2 + R2 + SELECT** (ou "Opções" na pergunta de sair, para controles sem gatilhos): Continuar, Salvar estado, Carregar estado, Screenshots, Ver manual, Sair do jogo. Desde a 1.0.0 |
| Estados salvos | 4 por jogo, comprimidos em zstd. Carregar mantém o save atual do cartucho quando dá para separá-lo da RAM de trabalho (`SaveGate::after_load`); senão a RAM do estado entra inteira |
| Saves | **igual ao console original**: bateria do cartucho (`saves/<console>/<rom>.srm`) (um por jogo). Gravado no disco assim que muda (checado a cada ~2 s, escrita atômica; jogo de Super FX ou SA-1 que usa essa RAM de rascunho tem limite, ver `SaveGate` em `saves.rs`), porque no Pi a energia pode cair a qualquer hora |
| História do jogo | primeira execução, tempo de jogo, últimas 3 partidas e "Zerado" (marcado à mão, X na ficha): `saves/history/<console>/<rom>.txt`, à parte do save, escrita atômica a cada minuto e ao sair. Pausa não conta; partida < 1 min não entra; sem relógio acertado pela rede, soma sem data |
| Sons | só o encaixe e o desencaixe do cartucho (os do SixteeN, `crates/app/assets/sfx/`), com o cartucho animado nas batidas. O mesmo som para todos os consoles |
| Filtro | bilinear em todos os cores (`ScaleMode::Linear`, igual aos apps) |
| Rede | liga/desliga nas opções: Wi-Fi + Samba (`smb://sixteen-pi.local/sixteen-pi`: roms, saves, assets, bios) + SSH por chave, juntos, pelo `/usr/local/bin/retroplay-net on\|off` (sudo liberado só para ele, para desligar e para reiniciar o serviço). A pasta de jogos é aberta sem senha só para a rede local (10.x, 172.16-31.x, 192.168.x) |

### Sinal: a imagem da época

Na imagem do jogo vai o bilinear numa passada só, direto para a tela, em
todos os consoles (a passada 2× numa textura intermediária saiu na 4.2.0,
a pedido). O filtro RF do
blargg (crate `ntsc` do SixteeN/PolystnX) saiu na 1.9.0, a pedido: custava
~7 ms por quadro na CPU e, com o Pi já no limite (o `snes9x` atual leva
~13 ms quando o Pi rebaixa o clock por subtensão), derrubava o SNES para
~42 fps. Antes disso o PSX já ia sem ele.

**A curva do tubo do SixteeN** (`crt.rs`, opção "Curva da tela",
`crt_curve`, ligada por padrão) vai só na imagem do jogo, em todos os
consoles: a malha 32×32 com barril (`CRT_WARP = 0.06`). O meio das
bordas fica no lugar e os cantos são puxados 3% para dentro em cada eixo, o
que arredonda o canto e curva a imagem inteira. Mesma conta de
`build_crt_mesh` do SixteeN. Vale para 4:3 e esticado. É só geometria
(`render_geometry`), barata no Pi.

**Scanlines bem suaves** (opção "Scanlines", `scanlines`, ligadas por
padrão; voltaram na 4.2.0, a pedido): uma textura de 1 × 2h px (h = linhas
do core), uma linha transparente e outra preta com alfa 42, esticada com
bilinear por cima da imagem, na mesma malha da curva. Uma por linha do
core, no máximo ~16% mais escuro. Custo: um retângulo a mais na GPU, nada
na CPU.

Desde a 1.1.0 não há vinheta nem brilho do vidro, e desde a 1.9.0 nem o
blargg. Os efeitos são o bilinear (todos), a curva e as scanlines no jogo
(opções). As telas do sistema vão retas, sem efeito.

### Cores libretro

| Console | Core | Formatos |
| --- | --- | --- |
| SNES | `snes9x` (atual, não o 2010) | .sfc .smc .zip .sixt |

### Logo

"SixteeN Pi" em vermelho, itálico condensado, com a faixa vermelha
"RETROCONSOLE SYSTEM" embaixo (letras vazadas). A arte original fica em
`assets/brand/sixteen-pi-logo.jpg` (fundo preto, para o README); o app
embute `crates/app/assets/brand/sixteen-pi-logo.png` (fundo transparente) e
usa a mesma logo em todas as telas. A etiqueta gravada na base do console é
"SixteeN Pi" em texto, numa cor só. Fundo grafite. No boot, uma bolinha girando com a porcentagem e
uma curiosidade sorteada entre as dos consoles e as dos jogos famosos, 2 ou mais para cada jogo
(`crates/app/src/facts.rs`). A tela de loading do jogo mostra uma curiosidade do console. Sem slogan. O nome passou por RetroPlay_OS e
retroBR_OS e RetroMachine_OS antes de SixteeN Pi (o irmão do SixteeN para o
Raspberry Pi). Desde a 1.13, hostname e pasta da rede são
`sixteen-pi`, nas instalações novas e nas antigas (o `rename-net.sh`, chamado
pelo `deploy-pi.sh` e pelo `setup.sh`, faz a troca). Binário, usuário e serviços systemd
continuam `retroplay`, e os ids dos launchers do Zaparoo continuam
`RetroMachine<sistema>`, para não quebrar os Pis já instalados.

**Fonte única: Varela Round** (Google Fonts, licença OFL) no sistema
inteiro: boot, lista de jogos, opções, "insira um cartucho"
e mensagens. Textos em caixa normal ("Escolha o console"), sem caixa-alta.
O arquivo `.ttf` vai embutido no binário (a OFL permite).

### Telas

Todas desenhadas numa tela lógica de 1280×720 (`paint.rs`, `menu.rs`) que
passa pelo tubo, como o jogo.

1. **Boot** *(feito)*: linha da TV abrindo, logo, barra de carga, versão.
   *(Fase 2: um PNG no framebuffer logo no começo do boot do Linux.)*
2. **Console** *(saiu na 1.0.0: do boot vai direto para a lista, que ganhou a hora e os controles no alto)*: foto de cada console com jogos, nome e contagem;
   o escolhido ganha moldura lilás. A hora grande no canto de cima à
   direita, com os controles embaixo. Só aparece se houver mais de um console.
   Não lembra o último console nem o último jogo (decisão: sempre começa do
   primeiro). *(SELECT abre as configurações.)*
3. **Jogos** *(feito)*: lista compacta ocupando **47%** da tela, ~21 linhas,
   seleção roxa com borda lilás, nomes longos com reticências, todos na
   mesma cor clara. No topo, uma
   **faixa clara** (cor do plástico do console) com a logo do console e a
   contagem; logos com branco (NES, PSX) saem escuras. Capa num quadro de
   até **600×388**, todas com a mesma altura, sempre 1:1 (nunca ampliada), presa no topo da lista com
   moldura igual nos quatro lados. Embaixo, alinhados à borda da moldura com um filete roxo:
   **título; ano e editora; região, nota e tempo para zerar**. Cima/baixo com repetição, esquerda/direita pula página, L/R
   pula letra, B joga, X abre o histórico, A abre o manual, Y alterna capa e contracapa, R2 abre os screenshots.
4. **Mídia entrando** *(feito)*: ver "A mídia que entra" abaixo; depois de
   ~2 s o jogo liga.
5. **Configurações** *(feito)*: SELECT na lista (abre até
   sem jogo nenhum, para ligar a rede e copiar ROMs). Linhas: **Rede**
   (Wi-Fi + pasta de jogos + SSH), **Tela do jogo** (4:3 / esticada),
   **Mostrar FPS e temperatura**, **Modo Zaparoo**, **Reindexar jogos**,
   **Desligar** (pede A duas vezes). Grava o `retroplay.cfg` na hora. No topo,
   `<hostname>.local · <IP>` (`sixteen-pi`) ou "rede desligada". Parear Bluetooth fica para a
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
  600×388, cartucho 384×246, disco 324×324. Anos em `<console>/infos/<rom>.txt` (`ano = 1991`).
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
O SixteeN Pi conversa com ele de dois jeitos:

1. **Launchers custom**: um `.toml` gerado pelo SixteeN Pi
   (`zaparoo::launchers_toml`) com um `[[launchers.custom]]` por console
   (`RetroMachineNES`, `RetroMachineSNES`, `RetroMachineGenesis`, `RetroMachineGameboy`;
   os ids ficaram com o nome antigo de propósito, para não quebrar os Pis
   já instalados), apontando para
   `~/dados/roms/<console>/` e com
   `execute = "retroplay-ctl launch [[system_id]] \"[[media_path]]\""`,
   `lifecycle = "background"`. O `retroplay-ctl` entrega o pedido ao app por um
   socket local e sai. O jogo roda dentro do app.
2. **API local** `ws://127.0.0.1:7497/api/v0.1` (JSON-RPC, sem auth no
   localhost, funciona com a rede desligada): `tokens.added` mostra o
   cartucho entrando, `tokens.removed` começa a contagem para a pergunta de
   fechar.

O SixteeN Pi ejeta por conta própria em vez de usar o hold mode do Core, porque o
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
`**launch.random:NES`. IDs de sistema: `NES`, `SNES`, `Genesis`, `Gameboy`.

**Modo Zaparoo** (`zaparoo_mode = on`, nas opções):

- sem tela de console e sem lista de jogos: depois do boot vem
  "Insira um cartucho";
- L+R+START+SELECT desligado: o jogo só sai tirando o cartão;
- segurar START+SELECT por 3 s na tela "insira um cartucho" abre as opções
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
  - [x] Medir fps no Pi 3 B+: a 1100 MHz (`arm_freq=1100`, padrão desde a
    1.9.1) o Yoshi's Island (Super FX 2) fica em 60 fps com ~9,5 ms de core;
    a 900 MHz cai para 54–59. Sem o filtro RF, o Power Rangers leva ~6,5 ms
    a 1400 MHz.
  - [x] Core numa thread própria (4.3.0): o Star Fox (Super FX) leva ~13 ms
    de core a 1100 MHz e ficava em 52–54 fps. Acima de 12 ms por quadro
    (core + envio + desenho), ou com 2 quadros pulados no mesmo segundo, o core calcula o próximo quadro em paralelo
    com o desenho (um quadro de atraso, só quando precisa), e o frame skip
    deixa de desenhar um quadro atrasado (nunca dois seguidos).
  - [x] Quadro repetido não é reenviado nem redesenhado (4.6.0): a GPU e a
    CPU descansam nos jogos a 20 ou 30 fps e nas telas paradas.
  - [ ] Scanlines e máscara dos `LookFx` (o RF do SixteeN não usa; o
    Composite usa scanlines 0,12).
  - [ ] Samba.
- **Fase 1, caminho feliz**: console, lista e jogo na paleta do sistema, capas de
  SNES e PSX, atalho de saída, 4:3/esticado.
  - [x] `retroplay` liga o sistema: boot com a logo → escolha do console →
    lista (47%, capa 560×420 1:1, ano embaixo) → mídia entrando
    (foto do cartucho no slot, CD girando, genérico com a capa) → jogo →
    L+R+START+SELECT volta para a lista. Telas em 1280×720 passando pelo
    tubo, Varela Round embutida, paleta do sistema. Cima/baixo com repetição,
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
  - [x] Samba: `[sixteen-pi]` (a pasta `~/dados`; era `[retroplay]` antes da 1.13)
    sem senha só na rede local; `avahi` para o `sixteen-pi.local`.
  - [x] `retroplay.service`: liga no tty1 com kmsdrm, sem login, reinicia se
    cair. `getty@tty1` desligado.
  - [x] Boot em duas etapas: `retroplay-splash.service` escreve o boot do
    SixteeN Pi (capturado no Mac pelo `deploy-pi.sh`) direto no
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
    SixteeN Pi" com os primeiros passos e passa para o firstboot do Pi OS
    (chaves do SSH, ID do cartão, reinicia). Antes a TV ficava preta.
  - [x] Driver da GPU (`libgl1-mesa-dri`, vc4) na imagem: sem ele o SDL caía
    no renderer por software, sem bilinear e lento (o SNES pixelado do
    primeiro teste). O app avisa no log se cair no software.
  - [x] 720p no `cmdline.txt` (`video=HDMI-A-1:1280x720@60`): com o driver
    KMS o `hdmi_mode` do `config.txt` é ignorado. `splash` no cmdline para o
    firstboot não apagar o `quiet`.
  - [x] ~~Opção "Curva da tela (TV de tubo)"~~: saiu na 1.0.2, com o tubo
    fora da imagem do jogo. Voltou na 1.1.0, só com a curva (sem vinheta
    nem brilho do vidro).
  - [x] Wi-Fi e SSH pela TV (Opções): **Wi-Fi** lista as redes (sinal,
    cadeado, a atual marcada) e pede a senha num teclado na tela (direcional
    anda, A digita, B apaga, X troca aA#, START pronto); **SSH** liga e
    desliga só o SSH; **Trocar a senha do SSH**. O app chama
    `retroplay-net scan|connect|ssh|ssh-password` numa thread; senhas vão
    pela entrada padrão, nunca na linha de comando.
- **Fase 3, acabamento**: pareamento BT pela TV, capas de NES e Genesis,
  nome final, logo e jingle.
  - [x] Nome: **RetroMachine_OS**. Logo: losango do SNES +
    "RetroMachine" + pastilha "OS", botões do SNES americano. Tema grafite.
  - [x] Nome novo: **SixteeN Pi** (1.13.0), logo vermelha "SixteeN Pi" com
    a faixa "RETROCONSOLE SYSTEM".
  - [x] ~~Opção **Tema**~~ (saiu na 1.0.0) (`theme = 90s|80s`, padrão anos 90). Anos 90: grafite
    com o losango do SNES americano. Anos 80: preto e cinza do NES, logo com
    o direcional em cruz e os botões B e A vermelhos, destaques em vermelho.
    Trocar o tema regrava o `splash.bmp` para o boot do Pi seguir o tema.
  - [x] ~~Tema **anos 90 CD**~~ (saiu na 1.0.0) (`theme = 90s-cd`): o PlayStation, losango com
    os símbolos dos botões (triângulo verde, círculo vermelho, X azul,
    quadrado rosa) vazados sobre botões escuros, destaques no azul do X e no
    verde do triângulo. A opção Tema alterna anos 90 → anos 90 CD → anos 80.
  - [x] ~~**Scanlines suaves**~~ (saíram na 1.1.0) (opção, ligadas por padrão), do SixteeN: uma
    textura de 2 px de largura com o degradê de cada linha (claro no meio,
    escuro na divisa), multiplicada na mesma malha curva do tubo. Força 0,20
    ("light" do SixteeN), que some perto de 2 px por linha (moiré): em 720p
    com 224 linhas, uma linha a cada 3,2 px e no máximo 12% mais escuro. No
    jogo, uma por linha do core; nas telas, como 240 linhas. Custo: uma
    passada a mais com uma textura minúscula. Medir no Pi junto com o fps.
  - [x] **Tela do jogo: 4:3 + console** (`aspect = 4:3-console`), o
    terceiro valor da opção (4:3 → 4:3 + console → esticada): o jogo encosta
    à esquerda (960×720) e a barra da direita mostra, embaixo, o console
    visto de frente com o cartucho do jogo encaixado, parado, nas proporções
    do painel do SixteeN (bloco largo e baixo, base de plástico em 40% dele,
    boca preta fina com moldura, cartucho em pé ocupando o espaço acima,
    50% para dentro no SNES e 40% no NES/Mega Drive). Na face da base, no
    lugar da etiqueta "SNES Xperience" do SixteeN, a logo do SixteeN Pi
    (losango + nome) gravada em cinza. O slot é o do SNES (bege) em todos os
    consoles, com a boca fina (2 px e moldura de 1 px). No PSX, o CD fica em
    pé no slot, largo (92% do slot), metade para dentro, girando devagar
    (24°/s): desenhado a cada quadro por cima do painel, recortado na boca. Desenhado uma vez por jogo
    numa textura; a cada quadro é só uma cópia. O FPS vai para o alto dessa
    barra.
  - [x] A barra do "4:3 + console" completa: no alto, relógio e "jogando
    há X min" (e o FPS, se ligado); a logo do jogo (`assets/<console>/logo`,
    do SixteeN e do PolystnX) ou o nome grande; nome, ano e editora;
    região, nota (IGDB) e tempo para zerar (HowLongToBeat, história e
    completo); os controles que valem no jogo (sair com L+R+START+SELECT ou,
    no modo Zaparoo, tirando o cartão; onde fica o progresso); "salvo às
    14:30" quando a bateria/memory card grava; e o console embaixo. Parte
    fixa numa textura; as linhas vivas mudam a cada 10 s. O relógio usa o
    fuso lido uma vez na abertura (a imagem vem em America/Sao_Paulo):
    criar processo com o core do PSX rodando travou o jogo no Mac.
  - [x] `infos/<rom>.txt` com ano, editora, região, nota, zerar e completo
    (minutos). O import completa o que falta sem apagar o que foi editado.
  - [x] Curva do tubo (barril) só na imagem do jogo: as telas do sistema
    (boot, splash, listas, opções) ficam retas, com vinheta, brilho do vidro
    e scanlines. (Na 1.0.2 o jogo também ficou reto, sem o tubo, e as
    scanlines passaram a ser só do jogo.)
  - [x] Lista de jogos com mais infos embaixo da capa: "ano · editora" e
    "região · nota · zerar" (o que houver em `infos/<rom>.txt`).
  - [x] **Banco de infos fixo**: as tabelas do SixteeN e do PolystnX
    embutidas no binário (`crates/domain/data/`, `infodb.rs`), lidas numa
    thread no boot; `infos/<rom>.txt` do usuário vale por cima. A `.img`
    não leva mais as artes de amostra: capas, cartuchos e logos dos jogos
    são do usuário (só as fotos e logos dos consoles vão junto).
  - [x] **Semver** (1.0.0), `CHANGELOG.md`, versão no boot, no Sobre e nas
    Informações técnicas.
  - [x] **Atualização pela rede**: `update_url` no `retroplay.cfg` aponta
    para um `manifest.json` (versão, url, sha256, notas) gerado por
    `scripts/release.sh`. O sistema procura ao ligar (com rede) e em
    Configurações → Atualização; instalar baixa o pacote, confere o SHA-256,
    troca o binário com `rename` (atômico) e reinicia o serviço. Sem
    repositório público por enquanto: o endereço é configurável.
  - [x] Botões: **A** avança/seleciona, **B** volta, **SELECT** abre as
    **Configurações** (antes "Opções", com START). Nas dicas, START e SELECT
    aparecem escritos numa pastilha (antes um "≡", que lembrava o Xbox).
    START continua confirmando no teclado e, com SELECT, segurado 3 s no
    modo Zaparoo.
  - [x] Ícones das fontes dos dados (os do SixteeN): IGDB ao lado da nota e o
    "H" do HowLongToBeat nos tempos, na lista e na barra do jogo.
  - [x] Logo no topo da escolha do console.
  - [x] Logo de cada console (versões americanas, domínio público no
    Wikimedia Commons) embaixo da foto, no lugar do nome:
    `assets/consoles/<console>_logo.png`, com o texto preto clareado para o
    fundo escuro (`cargo run --example console_logo`). Sem logo, o nome.
    A mesma logo, pequena, no topo da lista de jogos, com a contagem ao lado.
  - [x] Opções → **Sobre** (versão, o que é, créditos: libretro, blargg,
    Zaparoo, Varela Round, Evan-Amos, a família) e → **Informações técnicas**
    (placa, sistema, kernel, temperatura, CPU, memória, armazenamento, tempo
    ligado, nome na rede, IP, Wi-Fi, Zaparoo, vídeo, jogos), atualizadas a
    cada 2 s. A lista de opções rola (11 linhas à vista, setas indicam mais).
  - [x] Tela de espera do cartão (modo Zaparoo; era "Insira um cartucho"):
    vitrine desde a 1.5.0, redesenhada na 4.8.0 com o esqueleto da tela do
    cartucho entrando: fundo do app, o console no mesmo lugar com o slot
    vazio, o selo do Zaparoo nas ondas de NFC onde o cartucho vai aparecer,
    "Encoste o cartão" ao lado, a hora e o status (bolinha verde/vermelha) no
    canto, e as capas numa fileira, com a moldura da lista, passando devagar.
    Os textos falam só do cartão NFC, nunca de cartucho.
  - [x] Fonte única Varela Round, textos em caixa normal.
  - [ ] Jingle do boot.
- **Fase 4, Zaparoo**: Core ARM64 como serviço, launchers custom,
  `retroplay-ctl`, cliente da API, tela "insira um cartucho" e o modo Zaparoo.
  - [x] Domínio: IDs de sistema, eventos da API, launchers `.toml`,
    protocolo do `retroplay-ctl`, slot com a regra dos 3 s e a pergunta de
    fechar, `zaparoo_mode` no config. Tudo com testes.
  - [x] App (`zap.rs`): cliente WebSocket da API (reconecta a cada 3 s, sem
    barulho se o Core não estiver rodando) e o socket `~/retroplay/ctl.sock`.
    `retroplay-ctl` é o próprio binário (link em `/usr/local/bin`), que
    entrega `launch\tSISTEMA\tcaminho` e sai. Testado no Mac de ponta a
    ponta (ctl → mídia entrando → snes9x) e com um Core de mentira na API.
  - [x] Telas: "Insira um cartucho" (slot vazio, "Lendo o cartão…",
    "Cartucho não reconhecido", "Zaparoo conectado/desligado"); no jogo, a
    emulação para e aparece "Deseja fechar o jogo? Para continuar, reinsira
    o cartão." (A fecha; o mesmo cartão continua; outro cartão troca).
  - [x] Modo Zaparoo: boot cai em "Insira um cartucho", sem listas; segurar
    START+SELECT 5 s abre as opções; ao fechar as opções a tela segue o modo.
  - [x] `setup.sh`: Zaparoo Core 2.24.0 (arm64) em `~/zaparoo`, serviço do
    usuário `zaparoo.service` (`-daemon`, linger: liga sem login),
    `zaparoo -install hardware` (udev dos leitores), grupo `dialout`,
    launchers em `~/.local/share/zaparoo/launchers/retroplay.toml`
    (`retroplay zaparoo-launchers`).
  - [ ] No Pi: confirmar a pasta de launchers (a doc não diz o caminho no
    Linux), o leitor (PN532/ACR122U) e o payload real de `tokens.removed`.

## Riscos

- `snes9x` atual com SuperFX/SA-1 no Pi 3 a 60 fps (o `snes9x2010` erra o Top Gear 3000 e outros jogos de chip especial). Confirmado a 1100 MHz com o Yoshi's Island.
  É o primeiro teste da Fase 0.
- `pcsx_rearmed` no aarch64 precisa ser confirmado a 60 fps (o plano antes
  era ARMv7, mudou por causa do Zaparoo).
- As telas do sistema desenham numa textura de 1280×720 e passam pelo tubo
  a cada quadro: medir o custo no VideoCore IV.
- `pcsx_rearmed` precisa da BIOS do usuário em `dados/bios/` (na rede: `bios/`).
- O payload de `tokens.removed` do Zaparoo não está documentado; o
  SixteeN Pi trata o `uid` como opcional.
