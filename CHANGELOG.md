# Changelog

O SixteeN Pi (antes RetroMachine_OS) segue o [Versionamento Semântico](https://semver.org/lang/pt-BR/):
`MAJOR.MINOR.PATCH`.

- **MAJOR**: muda algo que quebra o que já está no cartão (o layout das
  pastas da rede, o formato do `retroplay.cfg`, o que a atualização espera).
- **MINOR**: coisa nova que não quebra nada (tela, opção, tema, console).
- **PATCH**: correção.

A versão fica em `Cargo.toml` (`[workspace.package] version`), aparece no
boot, em Configurações → Sobre e em Informações técnicas, e é a que a
atualização compara. Cada versão publicada ganha uma tag `vX.Y.Z`.

## [4.8.0] — 2026-12-26

- Saída em 1080p, opcional: `resolution = 1920x1080` no `retroplay.cfg`. O
  app troca o modo da TV ao abrir; sem 1080p a 60 Hz na TV, fica em 720p. O
  padrão segue 720p, e nele nada muda. O fps em 1080p ainda não foi medido
  no Pi.
- Em 1080p, o painel do "4:3 + console" é desenhado no tamanho real: a
  etiqueta do cartucho, a logo e os textos têm 2,25× mais pixels. As telas
  do sistema seguem em 720p, ampliadas.
- O cache de miniaturas (e o `retroplay thumbs`) faz também o cartucho e a
  logo no tamanho do painel em 1080p.
- O log mostra o tamanho da saída ao abrir.
- **Som do cartucho**: encaixe ao ligar o jogo e desencaixe ao sair, os
  mesmos do SixteeN, com o cartucho andando nas batidas do som.
- **Saída animada**: ao fechar o jogo, o cartucho sai do console e a tela
  diz quanto tempo você jogou. A ou B pulam.
- **História do cartucho**: primeira execução, tempo de jogo, últimas
  partidas e se foi zerado, em `saves/history/<console>/<rom>.txt`, à parte
  do save. Pausa não conta, e partida de menos de 1 minuto não entra. Sem
  rede desde que ligou, o Pi não sabe o dia: a partida soma o tempo, sem data.
- Lista de jogos: o seu tempo ao lado do ano e da editora, e o selo
  "Zerado" com a data sobre a capa.
- START na lista abre a ficha do jogo, com o seu tempo ao lado dos do
  HowLongToBeat. X marca ou desmarca como zerado.
- Painel do "4:3 + console": "Sua história" abaixo do ano e da produtora,
  com o tempo desta partida; depois os controles, e o console embaixo, logo
  acima das medidas do sistema.
- Modo Zaparoo: a tela "Encoste o cartão" ganhou o visual do resto do app.
  O console já aparece nela, de slot vazio, no mesmo lugar em que o cartucho
  entra em seguida; as capas passam numa fileira, com a moldura da lista.
- Os cores libretro agora são compilados pelo projeto
  (`scripts/build-cores.sh`), em commits fixos. Os prontos do libretro
  passaram a pedir um sistema mais novo que o Pi OS Bookworm: numa
  instalação nova, SNES, Mega Drive e Game Boy não abriam.
- Página do projeto em `site/` (GitHub Pages), em português e inglês.
- A imagem do cartão leva os textos das licenças (`~/retroplay/licenses/`) e
  sai com o SHA-256 ao lado.

## [4.7.1] — 2026-12-15

- X na lista não mostrava a contracapa: a limpeza da memória das capas
  cancelava a abertura dela a cada quadro, e a capa frontal ficava na tela.

## [4.7.0] — 2026-12-15

- Lista de jogos: X mostra a contracapa no lugar da capa, e X de novo volta
  para a capa frontal (a opção fica ao lado de "manual" e só aparece se o
  jogo tem contracapa). Ao passar para outro jogo, volta a capa frontal.
  Vem do `backcover` do `.sixt` ou de `assets/<console>/backcover/`.
- A contracapa entra no cache de miniaturas (no Pi e no `retroplay
  thumbs`), depois das outras artes. O `retroplay import` também a copia.
- As capas da lista têm todas a mesma altura, 388 px (a do Final Fight Guy);
  antes iam de 380 a 420. As miniaturas das capas são refeitas uma vez.
- Painel do "4:3 + console": o console fica logo abaixo do ano e da
  produtora. Sobrava um vão de ~65 px em cima do cartucho de SNES.
- Painel: logo de jogo preta ou muito escura (RoboCop Versus The
  Terminator, True Lies, Mortal Kombat 3...) ganha um contorno claro. As
  que já se leem bem não mudam.

## [4.6.1] — 2026-12-15

- O Star Fox regravava o save no cartão SD a cada 2 s (750 vezes em 25
  minutos): o cartucho não tem bateria, mas o core mostra a RAM de trabalho
  do Super FX como se fosse save. Agora o cabeçalho da ROM diz se há
  bateria, e sem ela nada é gravado. O Yoshi's Island (com bateria) salva
  como antes.

## [4.6.0] — 2026-12-15

- Menos corrente da fonte no jogo: quando o core entrega a mesma imagem do
  quadro anterior (jogos a 20 ou 30 fps, Super FX, menus, telas paradas),
  ela não é mais convertida, enviada e desenhada de novo. Em aberturas e
  menus de 5 jogos de SNES, 42% a 88% dos quadros eram repetidos (Star Fox:
  77%). O log do jogo mostra quantos ("repetidos").
- Com a tensão da fonte baixa (aviso do firmware), as miniaturas de fundo
  passam para uma thread só, descansando tanto quanto trabalham, até 20 s
  depois do último aviso. Vários núcleos juntos são o que derruba a tensão.
- Informações técnicas: linha "Fonte", com a tensão agora.
- Se o core diz "repete o quadro anterior" logo depois de um quadro pulado,
  a imagem pulada vai para a tela (antes ficava a de dois quadros atrás).
- O binário é compilado para o Cortex-A53 do Pi 3.
- `setup.sh` desliga serviços que o SixteeN Pi não usa (ModemManager,
  triggerhappy, udisks2) e o Bluetooth, se não há aparelho pareado. Num Pi
  já instalado, rode `bash ~/retroplay/setup.sh` de novo.

## [4.5.1] — 2026-12-15

- A lista travava ao chegar num jogo ainda não visto, mesmo com o cache
  pronto: a capa era aberta em segundo plano no tamanho da caixa
  (560×420), mas desenhada pedindo o tamanho exato dela (548×420, por
  exemplo). Era outra chave, e a imagem era aberta de novo na thread da
  tela, a partir da arte original do `.sixt`: ~0,7 s por jogo no Pi 3. As
  capas antigas, todas 560×420, nunca caíam nisso. Agora o desenho usa a
  imagem já aberta. Medido no Pi rolando os 213 jogos: pior quadro de
  ~820 ms para 21 ms, p95 de 683 ms para 11 ms.
- O mesmo acontecia com a capa e o cartucho da tela de inserir, as capas
  da vitrine do Zaparoo e a logo do console no cabeçalho da lista.
- `retroplay shot scroll <relatório.txt>`: mede a rolagem da lista (segura
  baixo pela lista toda e depois toca jogo a jogo, a 60 quadros) e grava
  os quadros lentos com onde o tempo foi (subir textura, abrir imagem na
  hora, texto, desenho).

## [4.5.0] — 2026-12-15

- "Reindexar jogos" ganhou uma tela com status e progresso: a pasta é lida
  numa thread (a tela não trava mais enquanto isso), aparece quantos jogos
  há e quantos entraram e saíram, e em seguida as capas dos jogos novos
  são preparadas com barra, contagem ("318 de 852"), porcentagem e tempo
  estimado. Só depois disso a lista abre (A), então ela já rola sem
  esperar capa. B deixa o resto em segundo plano e vai para a lista.
- Durante a reindexação as miniaturas são feitas em três núcleos (no uso
  normal, em segundo plano, continuam dois).
- `retroplay shot reindex-scan|reindex|reindex-done`: capturas da tela nova.

## [4.4.1] — 2026-12-13

- A primeira leva de miniaturas era lenta: no Pi 3 cada arte de `.sixt`
  leva ~0,6 s, e a lista ia mais rápido que a preparação de fundo (uma
  capa por vez), então cada jogo esperava a sua na primeira passada.
  Agora o cache pode ser feito no Mac e chegar pronto:
  `scripts/biblioteca-pi.sh` copia os `.sixt` do SixteeN para o Pi, faz as
  miniaturas aqui com `retroplay thumbs` (213 jogos em ~4 s) e manda para
  `~/retroplay/cache/art/`.
- A chave do cache não depende mais da pasta (vai pelo nome do `.sixt`,
  tamanho e data em segundos, com um hash estável): a miniatura feita no
  Mac vale no Pi. As do 4.4.0 são refeitas uma vez.
- O que faltar no Pi é preparado em duas threads em vez de uma.

## [4.4.0] — 2026-12-13

- Arquivos `.sixt` do SixteeN: um `.sixt` em `roms/<console>/` aparece na
  lista e joga como uma ROM solta. A capa (`box`), o cartucho, a logo e o
  manual em imagens (`manual/001.jpg`...) vêm de dentro dele, antes da
  arte de `assets/`. Se o mesmo jogo estiver em `.sixt` e solto, a lista
  mostra só o `.sixt` (o arquivo solto fica, e o save é o mesmo). O `manual.pdf` não abre no Pi. O Zaparoo também
  aceita `.sixt` (os launchers são refeitos pelo `setup.sh`).
- Cache de miniaturas, o mesmo do SixteeN: a arte grande (a dos `.sixt`,
  em altíssima resolução) é reduzida uma vez para o tamanho de cada tela e
  guardada em `~/retroplay/cache/art/`; nas próximas vezes abre em poucos
  ms. Sem transparência ela é gravada em JPEG (qualidade 92), com
  transparência em PNG; o cache tem teto de 768 MB.
- Assim que a biblioteca é lida, uma thread prepara em segundo plano as
  miniaturas de todos os jogos em `.sixt` (capas da lista primeiro), para
  a lista rolar liso já na primeira passada. Ela para enquanto um jogo roda.
- Arte muito grande é reduzida primeiro por média e só depois pelo
  Lanczos (só o Lanczos levava segundos no Pi 3), e imagens acima de
  8192 px ou 160 MB são recusadas.
- Tema grafite (padrão): o fundo das telas deixa o degradê cinza e vira um
  cinza chumbo sólido (`#2F2F34`).
- A vitrine do Zaparoo pegava as capas dos Extras na pasta errada.

## [4.3.1] — 2026-12-08

- Painel "4:3 + console": o cartucho americano do NES (foto em pé, mais alta
  que larga) agora ocupa a boca do slot inteira; antes cabia numa caixa
  deitada e ficava pequeno. A caixa passa a ter a proporção da foto.
- Painel "4:3 + console": a logo do jogo sobe para o topo da barra; saíram
  o relógio com o tempo jogando e a linha da região. O console fica logo
  abaixo do ano e da produtora, os controles vêm depois dele, e as medidas
  do sistema (FPS, temperatura, CPU e RAM) continuam no pé da tela.

## [4.3.0] — 2026-12-08

- O core roda numa thread própria. Quando o jogo não cabe num quadro
  (core + envio + desenho acima de 12 ms, como o Star Fox com Super FX, que
  ficava em 52–54 fps no Pi), o core calcula o próximo quadro enquanto o
  atual vai para a tela; abaixo de 9 ms volta ao normal (sem o quadro de
  atraso que o paralelo custa). A gravação da bateria também saiu da
  thread do desenho.
- Frame skip: se um quadro atrasa mais de meio quadro, o seguinte roda o
  core e toca o som mas não é desenhado (nunca dois seguidos), e o jogo
  segue na velocidade certa. O log mostra quantos foram pulados.
- A imagem do jogo vai para a GPU em RGBX, o formato nativo do GLES2,
  escrita direto na textura: antes o SDL convertia o RGB565 de novo a cada
  quadro na CPU (e o XRGB8888 passava por duas conversões).
- Sai a checagem de "quadro escuro" que rodava a cada quadro e não era
  usada.

## [4.2.0] — 2026-12-08

- Scanlines bem suaves no jogo (opção "Scanlines" nas configurações,
  `scanlines = on|off` no `retroplay.cfg`, ligadas por padrão): uma linha
  por linha do console, no máximo ~16% mais escura, curvando junto com a
  tela. Só um retângulo a mais na GPU, nada na CPU.
- Sai a passada 2× do bilinear: a imagem do jogo vai para a tela numa
  passada só (uma textura intermediária e um desenho a menos por quadro).

- Painel do jogo: SNES, Mega Drive e Game Boy com o console da mesma
  altura do NES (todos iguais na tela), com a faixa, o "16-BIT" e a
  etiqueta centrados no corpo maior. O SNES mantém a boca quase da largura
  da barra, então o cartucho segue grande (um pouco maior que antes) e
  entra 50% no slot.

## [4.1.2] — 2026-12-08

- Menos energia e calor: o menu só redesenha quando a tela muda. Parado
  numa lista ou nas opções, antes refazia a tela inteira e trocava a
  imagem 60 vezes por segundo; agora a GPU descansa (uma vez por segundo
  ainda redesenha, por segurança). Com o jogo parado (caixa de sair ou
  pergunta do cartão), a tela também só é desenhada quando muda.

## [4.1.1] — 2026-12-08

- Logo pequena (alto da tela de carregar e da lista, console do SNES no
  slot) sem a faixa "RETROCONSOLE SYSTEM", que serrilhava: fica só o nome,
  um pouco maior. Na logo grande (boot, consoles) nada muda.
- Memória da GPU (CMA) sem vazar: cada jogo aberto deixava a camada e as
  imagens da tela de carga (~4 MB) para trás, e com as medidas ligadas o
  texto do FPS perdia ~4 MB por minuto. O cache das telas agora tem teto
  (48 MB) e solta o que não é usado há mais tempo.
- Menos CPU e RAM: no máximo 2 capas decodificadas ao mesmo tempo (rolar a
  lista rápido abria dezenas juntas), o jogo usa uma fonte só (eram até
  4), o save é comparado sem copiar a SRAM, as medidas só são lidas quando
  aparecem, e o menu não consulta o disco a cada quadro.

## [4.1.0] — 2026-12-08

- Tema novo "noite": preto quase puro e um só destaque azul-petróleo, para
  a TV no escuro (`theme = noite` no `retroplay.cfg`).
- Mega Drive: o slot ganha o console de cima, preto, com o anel em volta da
  boca, as ranhuras e, na frente, "16-BIT" dourado e "SixteeN Pi" em prata.
- Game Boy: o slot é a traseira do console, roxa, com os parafusos, a barra
  de metal e a etiqueta cinza com "SixteeN Pi".
- Os círculos agora acompanham a escala do painel do jogo.

## [4.0.4] — 2026-12-08

- SNES: no painel do jogo o console fica mais baixo e a boca quase da
  largura da barra, e o cartucho aparece maior. NES, Mega Drive e Game Boy
  não mudam.

## [4.0.3] — 2026-12-08

- Corrige o reinício (SEGV) depois de abrir vários jogos em sequência: com
  `unsafe_textures` soltar uma textura não libera a GPU, e a CMA de 256 MB
  do Pi 3 acabava. Agora as texturas são destruídas de verdade: as do vídeo,
  do painel, da pergunta de sair e das fontes ao fim de cada jogo, e as
  capas e páginas do manual que saem da memória.

## [4.0.2] — 2026-12-08

- Lista de jogos mais fluida: a capa abre numa thread (decodificar o PNG no
  Pi 3 travava a rolagem). Enquanto a da seleção nova não fica pronta, a
  anterior continua na tela; as capas da seleção e das 3 vizinhas de cada
  lado são abertas antes, e as demais saem da memória.

## [4.0.1] — 2026-12-08

- Slots dos consoles redesenhados: o NES no estilo do Turbo Game (faixa
  escura com listras em asa e "SixteeN Pi"), o SNES simples (faixa com os
  botões lilases e a logo cinza) e o cartucho agora entra na boca do slot,
  com a borda da frente por cima, em vez de passar por trás.
- O painel do console durante o jogo usa o mesmo desenho do slot, do
  tamanho do cartucho (que aparece grande).

## [4.0.0] — 2026-12-08

- **O RetroAchievements saiu.** Sem login nas opções, sem painel de
  conquistas, sem avisos, sem hardcore e sem o crate `retroplay-ra`
  (rcheevos). Saem também as dependências `ureq`, `serde` e `md-5`. MAJOR
  porque a opção some das Configurações; a conta salva em
  `retroachievements/` ao lado do `retroplay.cfg` não é mais lida (pode ser
  apagada).
- Extras: o quadro mostra sempre os ícones dos três consoles (NES, Mega
  Drive e Game Boy), com ou sem jogos de cada um.
- Tela de inserção: o slot do cartucho agora é o do console (as abas do
  SNES, a porta do NES, as ranhuras do Mega Drive, a tampa do Game Boy), em
  vez de uma boca cinza igual para todos.

## [3.0.0] — 2026-12-08

- **O PSX saiu.** O SixteeN Pi não roda mais PlayStation: o console, o core
  `pcsx_rearmed`, o `.chd`/`.m3u`, o memory card (`.mcr`), a animação do CD
  girando (tela de entrada, painel "4:3 + console" e enquanto o core
  carrega), as curiosidades e as infos do PSX, a importação do PolystnX e a
  BIOS do PSX. Os Extras são **Game Boy, Mega Drive e NES**.
  - MAJOR porque quebra o cartão: a pasta `roms/psx` deixa de ser lida e o
    launcher `RetroMachinePSX` do Zaparoo deixa de existir. Nada é apagado:
    ROMs, saves e artes do PSX continuam no Pi, só não aparecem.
  - Mantido: o tema "anos 90 CD" (só a aparência) e o crate `retroplay-ra`
    (rcheevos) como está.
- Game Boy ganhou curiosidades na tela de boot.

## [2.2.1] — 2026-12-08

- Extras: na tela de consoles, o quadro dos Extras mostra as fotos dos
  consoles que têm jogos ali (NES, PSX, Mega Drive, Game Boy), em vez de uma
  imagem só.
- Manual: a página abre numa thread (aparece "carregando…" em vez de
  travar a tela) e a página seguinte e a anterior são abertas adiantadas;
  só essas três ficam na memória.
- Manual: o ícone de página (◀ ▶) não existia na fonte e saía quebrado; as
  setas agora são desenhadas em botões.

## [2.2.0] — 2026-12-08

Refaz, nesta árvore, o que a linha 2.x tinha no Pi e não chegou ao
repositório (a 2.1.2 que rodava lá era de outra árvore; o deploy da 1.13.0
por cima dela derrubou a lista e travou o serviço). A versão sobe para 2.2.0
para ficar acima da 2.1.2 que a atualização pela rede compara.

- **Watchdog**: o app avisa o systemd que está vivo a cada segundo (laço de
  eventos, no menu, no carregamento e no jogo). O `retroplay.service` agora
  tem `WatchdogSec=30`, `StartLimitIntervalSec=0` e grava o fim do log em
  `~/dados/crash.log` quando cai ou trava (`retroplay-crashlog`). Sem o
  aviso, um binário sem watchdog era morto a cada 30 s.
- **Extras**: o SixteeN Pi é focado no SNES. O SNES tem a sua aba e os jogos
  dos outros cores (NES, PSX, Mega Drive, Game Boy) ficam juntos na aba
  **Extras**, com o console de cada jogo na linha. Cada jogo liga no seu
  core, e o cartão Zaparoo de um jogo extra abre a aba Extras. Artes e infos
  continuam em `assets/<console>/`; a foto e a logo da aba são
  `assets/consoles/extras.png` e `extras_logo.png`/`extras_logo_light.png`.
- **Game Boy** (`gambatte`, `.gb`, `.gbc`, `.zip`, pasta `roms/gameboy`):
  console novo, com launcher do Zaparoo (`RetroMachineGameboy`).
  RetroAchievements trata tudo como Game Boy (id 4): jogos `.gbc` podem não
  achar conquistas.
- Não recuperado da 2.x (não havia código para copiar): `cores-ab`
  (variantes de core), qualquer outro ajuste só da 2.x.

## [1.14.0] — 2026-12-08

- Manual do jogo em imagens, como no SixteeN: na lista de jogos, o botão
  **Y** (aparece na dica quando há manual) abre o manual do jogo selecionado.
  As páginas ficam em `assets/<console>/manual/<nome da ROM>/001.jpg`,
  `002.jpg`... (JPEG, PNG ou BMP, em ordem natural; também vale um arquivo
  só, `<nome da ROM>.jpg`). Sem achar o nome exato, tenta o nome sem os
  sufixos entre parênteses. ◀ ▶ (ou L/R) viram a página, B volta. Só a
  página aberta fica na memória.

## [1.13.0] — 2026-12-08

- Nome novo: **SixteeN Pi**, o irmão do SixteeN para o Raspberry Pi (antes
  RetroMachine_OS). Logo nova, a vermelha "SixteeN Pi" com a faixa
  "RETROCONSOLE SYSTEM", no boot, no splash do Pi, no menu, em Sobre, na
  tela de espera do cartão e na de loading. É a mesma nos três temas (saem
  as quatro barras coloridas). A etiqueta na base do console vira
  "SixteeN Pi".
- O splash do Pi é regravado sozinho na primeira vez que uma versão nova
  abre (antes só na troca de tema), então quem atualiza pela rede já vê a
  logo nova no começo do boot.
- O User-Agent do RetroAchievements passa a ser `SixteeN-Pi/<versão>`.
- Continua igual, para não quebrar os Pis já instalados: binário, usuário,
  serviços systemd (`retroplay*.service`), pastas e os ids dos
  launchers do Zaparoo (`RetroMachineSNES`...).
- A `.img` gerada passa a se chamar `sixteen-pi-<versão>.img.xz`.
- Na rede o Pi passa a se chamar `sixteen-pi.local`, e a pasta vira
  `smb://sixteen-pi.local/sixteen-pi`. Vale para a `.img` nova e também para
  os Pis já instalados: o `scripts/deploy-pi.sh` (e o `setup.sh`) rodam o
  `rename-net.sh`, que troca o hostname e o `[retroplay]` do Samba. Atenção:
  depois disso o endereço antigo (`retroplay.local`, `smb://.../retroplay`)
  some, então atalhos da pasta e SSH precisam do nome novo. O usuário SSH
  continua `retroplay`. As telas mostram o nome que o Pi tem de verdade, e
  `deploy-pi.sh` e `pi-play.sh` tentam o nome novo e depois o antigo.

## [1.12.2] — 2026-12-01

- Tela de loading do jogo redesenhada: a capa à esquerda e o cartucho (ou o
  CD) entrando à direita, com o nome e "console · ano · editora" centrados
  embaixo. Sem capa, o cartucho fica sozinho no meio. Saiu a curiosidade
  da tela de loading. Entrou a mensagem "Carregando…" com uma barra que
  corre (sem porcentagem, porque não dá para saber quanto falta).

## [1.12.1] — 2026-12-01

- As curiosidades dos jogos saíram da tela de loading (que agora mostra só
  as do console) e entraram no sorteio do boot, junto com as dos consoles,
  com a etiqueta "Jogos de <console>".

## [1.12.0] — 2026-12-01

- Tela de loading do jogo mais cheia, mantendo o cartucho e o CD: a logo
  no alto, "console · ano · editora" e uma curiosidade embaixo. A curiosidade
  é do próprio jogo (214 curiosidades, 2 ou mais para cada um de 108 jogos
  famosos de NES, SNES, PlayStation e Mega Drive); sem curiosidade do jogo,
  mostra uma do console.
- O CD do PlayStation (e o cartucho) não travam mais ao abrir: o core carrega
  numa thread e a animação da entrada segue enquanto isso, sem recomeçar o
  giro quando a imagem do jogo aparece.
- Painel do console (4:3 + console): sai a nota e o tempo para zerar; as
  conquistas ocupam o lugar deles, logo abaixo da região. As medidas do Pi
  (FPS, temperatura, CPU, RAM) vão para baixo do console, alinhadas à
  direita. Sai o "salvo às". A etiqueta do console passa a ter a logo nova.

## [1.11.0] — 2026-12-01

- Boot: a barra de carga virou uma bolinha girando com a porcentagem no
  meio, e cada boot mostra uma curiosidade sorteada (109, só de NES, SNES,
  PlayStation, Mega Drive e dos jogos deles). O boot dura 5,5 s; A ou START
  pulam.
- Sem a tela preta entre o splash do Pi e a animação: a pasta de jogos é
  lida numa thread e o primeiro quadro sai logo. O splash agora é só a logo
  (parada), e a bolinha e a curiosidade entram quando o app abre.

## [1.10.0] — 2026-12-01

- Logo nova, mais plana: `retromachine_os` numa palavra só, sem emblema
  redondo nem sombra, e quatro barras embaixo com as cores dos botões do
  console do tema: SNES lilás/lilás/roxo/roxo, PlayStation
  verde/vermelho/azul/rosa, NES vermelho/vermelho/cinza-escuro/cinza-escuro.

## [1.9.1] — 2026-11-30

- CPU a 1100 MHz por padrão (`arm_freq=1100` no `config.txt`, pelo
  `setup.sh`). Tudo segue a 60 fps (o Yoshi's Island, com Super FX 2, leva
  ~9,5 ms por quadro) e o Pi puxa menos corrente: com fonte fraca, a 1400
  ele caía em subtensão e o firmware baixava o clock para 600 MHz.

## [1.9.0] — 2026-11-30

- Sai o filtro RF do blargg (NES, SNES e Mega Drive): a imagem do jogo é
  só o bilinear, em duas passadas como no PSX, e a curva (opção). Ele
  custava ~7 ms por quadro na CPU e derrubava o SNES para ~42 fps com o Pi
  rebaixando o clock por subtensão. O crate `ntsc` saiu do workspace.

## [1.8.1] — 2026-11-30

- O painel do "4:3 + console" travava o jogo por até 2 s ao ganhar uma
  conquista (e de novo quando o aviso saía): ele recarregava a capa, a logo
  e os ícones do disco a cada aviso. Agora o que já foi carregado fica em
  memória e só a seção das conquistas é redesenhada.
- O log do quadro mostra o tempo do RetroAchievements à parte (`ra`).

## [1.8.0] — 2026-11-30

RetroAchievements pelo `rc_client`, a integração que o RetroAchievements
pede aos emuladores (passo para pedir a aprovação do hardcore).

- rcheevos atualizado para a v12.5.0 oficial, com o `rc_client` (login,
  carga do jogo, desbloqueio com reenvio, ping com rich presence) no lugar
  das chamadas feitas à mão.
- Memória do jogo mapeada pelo `rc_libretro` (o mesmo do RetroArch): além
  da RAM do sistema, a SRAM e as outras regiões que as conquistas usam.
- Leaderboards: aviso no alto ao começar, falhar e enviar (com a posição),
  e o contador da tentativa no canto de baixo. Desafios armados e o
  progresso das conquistas medidas aparecem ali também.
- Hardcore só com core e opções que o rcheevos aceita; se o rcheevos não
  deixar pausar agora, a caixa de sair fica por cima do jogo rodando.
- O User-Agent leva o `rcheevos/12.5.0`. O aviso ao abrir diz o modo de
  verdade (hardcore ou softcore) ou que o jogo não tem conquistas.
- O que já foi ganho vem do servidor a cada jogo aberto; sem rede, o jogo
  roda sem conquistas (a fila em disco da 1.7.0 saiu: o rc_client reenvia
  enquanto o jogo estiver aberto).

## [1.7.0] — 2026-11-30

RetroAchievements (copiado do PolystnX e adaptado).

- Configurações → RetroAchievements: entrar com usuário e senha pelo
  teclado na tela. A senha vira um token e não fica gravada; a conta fica
  em `~/retroplay/retroachievements/`, fora da pasta da rede.
- No jogo: o hash da ROM identifica o jogo (SNES, NES, Mega Drive pelo MD5
  nas regras do RA; PSX pelo hash de disco do rcheevos), as conquistas são
  avaliadas a cada quadro na RAM do sistema e cada desbloqueio é enviado
  em hardcore, com fila em disco e reenvio se a rede faltar. A sessão
  começa no site (`startsession`, com ping a cada 2 min) e traz o que já
  foi ganho.
- Painel do "4:3 + console": abaixo dos controles, as conquistas (quantas,
  pontos, ícones) e, ao ganhar uma, o aviso com ícone, nome e pontos. Nos
  outros modos de tela o aviso aparece no alto. Ao abrir o jogo, o aviso
  "RetroAchievements · hardcore".
- Enquanto o RetroMachine_OS não estiver no registro de emuladores do
  RetroAchievements, o site grava os desbloqueios como softcore.
- O User-Agent segue o formato do RA: `RetroMachine_OS/1.7.0 (Linux)
  <core>_libretro/<versão>`.

## [1.6.0] — 2026-11-30

- Reset pelo controle: R + SELECT segurados por 3 s reiniciam o jogo, como
  o botão RESET do console, com o aviso "Jogo reiniciado". Com L ou START
  junto não conta (aí é o atalho de sair).
- Painel do "4:3 + console": sai a linha de progresso (bateria / memory
  card) e a nota do save; entra o atalho do reset nos controles.

## [1.5.6] — 2026-11-30

- PSX: a intro da BIOS volta a tocar. O pcsx_rearmed lê essa opção dentro
  do `retro_init`, e o app só a definia depois.
- PSX: o CD segue girando depois da tela de entrada, enquanto o jogo
  carrega e a tela do core ainda está preta, até a BIOS aparecer (no
  máximo 4 s).
- PSX: imagem mais suave, com duas passadas de bilinear (2× numa textura
  intermediária e depois para a tela) e o dithering do core desligado. As
  texturas do PSX continuam blocadas, porque o console desenha sem filtro.
- O log do core (BIOS encontrada, CD carregado...) aparece no log do app,
  no alvo `core`.

## [1.5.5] — 2026-11-30

- Capa da lista com moldura igual nos quatro lados (antes a sombra era
  deslocada para a direita e para baixo e parecia torta); o filete roxo e
  os textos alinham com a borda da moldura.

## [1.5.4] — 2026-11-30

- Logo do NES no cabeçalho da lista com o vermelho da Nintendo e o
  "ENTERTAINMENT SYSTEM" escuro (`nes_logo_light.png`), em vez de toda
  escurecida.

## [1.5.3] — 2026-11-30

- Foto do cartucho de NES (em pé) numa caixa mais alta na entrada do jogo,
  no lugar da caixa deitada do SNES, onde ficava miúda.

## [1.5.2] — 2026-11-30

- Modo Zaparoo: START+SELECT segurados por 3 s (eram 5) abrem as
  configurações.
- A pergunta do cartão retirado ("Deseja fechar o jogo?") ganha o mesmo
  desenho da caixa de saída, com o botão "Fechar o jogo".
- Tela de espera do cartão: a logo do RetroMachine numa faixa no alto.

## [1.5.1] — 2026-11-30

- Tela de espera do cartão: o selo do Zaparoo no meio das ondas de NFC, no
  lugar da logo horizontal ao lado do status.

## [1.5.0] — 2026-11-30

- Tela de espera do cartão (modo Zaparoo) nova: as capas dos jogos passam
  devagar ao fundo, e no meio uma faixa com "Encoste o cartão", ondas de
  NFC animadas, a hora, a logo do Zaparoo e o status (verde conectado,
  vermelho desligado). Sai a menção a cartucho: no modo Zaparoo é só o
  cartão NFC.
- A opção passa a se chamar "Modo Zaparoo (só cartão NFC)".

## [1.4.0] — 2026-11-30

- PSX: a intro da BIOS (logos da Sony e do PlayStation) toca antes do jogo,
  como no console. Precisa da BIOS de verdade em `bios/`.
- PSX: na entrada do jogo, o CD desce parado até o prato e só então gira,
  acelerando como o drive.
- FPS e temperatura ganham uma segunda linha: frequência da CPU (MHz) e RAM
  livre.
- NES com fichas: banco de infos embutido das mesmas fontes do SNES
  (No-Intro, libretro-database, IGDB e HowLongToBeat;
  `scripts/gen_infos_nes.py`).

## [1.3.1] — 2026-11-29

- Logos, cartuchos e CDs sem borda escura e serrilhada: o pixel
  transparente dos PNGs é preto, e a redução misturava esse preto na borda.
  Agora reduz com o alfa pré-multiplicado (na tela e no `retroplay import`).

## [1.3.0] — 2026-11-29

- A hora na tela de consoles, grande no canto de cima à direita, com os
  controles logo embaixo.
- Lista de jogos com todos os nomes na mesma cor (a mais clara); a linha
  escolhida continua em branco.

## [1.2.0] — 2026-11-29

Lista de jogos e saída do jogo.

- Lista de jogos: faixa clara no topo com a logo do console (mais contraste;
  as logos do NES e do PSX saem escuras).
- Capa presa no topo da lista, com sombra; embaixo, alinhados à esquerda com
  um filete roxo, o título, ano e editora, e região, nota e tempo para zerar.
- L+R+START+SELECT não fecha mais direto: o jogo para e aparece a caixa
  "Sair do jogo?" com Continuar (já escolhido) e Sair. Direcional troca, A
  confirma, B volta ao jogo.

## [1.1.1] — 2026-11-29

Fichas dos jogos mais completas.

- Banco de infos do SNES completado com o libretro-database (por CRC):
  jogos com ano de 1.388 para 3.597, com editora de 1.388 para 3.875
  (`scripts/fill_infos_libretro.py`).
- Linha do banco sem ano não é mais descartada: a editora, a nota e o tempo
  para zerar aparecem mesmo sem o ano (SNES e PSX).

## [1.1.0] — 2026-11-29

Imagem mais limpa.

- Saem as scanlines (e a opção "Scanlines" das configurações; a linha
  `scanlines` no `retroplay.cfg` é ignorada).
- Sai o tubo das telas do sistema (vinheta e brilho do vidro): agora vão
  retas, sem efeito nenhum.
- Volta a opção "Curva da tela (TV de tubo)" (`crt_curve`, ligada por
  padrão): só a curva (barril) na imagem do jogo, sem vinheta nem brilho do
  vidro.
- Os únicos efeitos: bilinear em todos, filtro RF do blargg no NES, SNES e
  Mega Drive. O PSX fica só com o bilinear.

## [1.0.2] — 2026-11-28

PS1 liso no Pi.

- Imagem do jogo só com o bilinear, reta na tela: saem a curva, a vinheta
  e o brilho do vidro do jogo (ficam nas telas do sistema). Sai a opção
  "Curva da tela".
- Scanlines só no jogo: as telas do sistema não têm mais.
- NES, SNES e Mega Drive continuam com o filtro RF do blargg, agora dividido
  em faixas de linhas nos 4 núcleos do Pi. O PSX vai sem o blargg, que
  derrubava o jogo para ~50 fps.
- Log de tempo por quadro (core, envio, desenho, present, pior quadro).

## [1.0.1] — 2026-11-28

Correções do primeiro teste no Pi.

- 720p desde o início do boot: o firmware também liga a TV em 720p
  (`hdmi_group=1`, `hdmi_mode=4` no `config.txt`), sem passar por 1080p.
- Sem lixo na tela no boot: a tela de boot espera o framebuffer do driver de
  vídeo (o do firmware é trocado no meio do caminho) e só escreve se o
  tamanho continuar o mesmo.
- Zaparoo Core 2.24.0 (era 2.22.1): o app do celular não pedia o PIN de
  pareamento e não conectava. Para parear, `~/zaparoo/zaparoo -pair` no Pi.
- Cartão encostado de novo depois de fechar o jogo volta a ligar: o app avisa
  o Core (`stop`) quando o jogo fecha; antes o Core achava que o jogo ainda
  estava aberto e ignorava o cartão.

## [1.0.0] — 2026-11-28

Primeira versão completa.

- Sistema para Raspberry Pi 3 B+ em Pi OS Lite 64-bit: liga direto na TV, sem
  login, com tela de primeiro boot e boot em duas etapas.
- NES, Super Nintendo, PlayStation e Mega Drive (cores libretro no processo),
  com o sinal de cada console (blargg RF ou Composite), bilinear, tubo do
  SixteeN (curva só no jogo, cantos e borda suaves), scanlines suaves.
- Escolha do console com fotos e logos; lista de jogos com capa, ano,
  editora, região, nota (IGDB) e tempo para zerar (HowLongToBeat), do banco
  de infos embutido.
- Mídia entrando antes de cada jogo (cartucho no slot ou CD).
- Tela do jogo: 4:3, 4:3 + console (barra com logo, infos, controles,
  relógio e o console com o cartucho ou o CD girando) ou esticada.
- Saves só como no console: bateria do cartucho e um memory card por jogo.
- Temas anos 90 (padrão), anos 90 CD e anos 80.
- Zaparoo: cartões NFC como cartuchos, modo Zaparoo, pausa ao tirar o cartão.
- Configurações (SELECT): rede, Wi-Fi com teclado na tela, SSH e senha,
  tela do jogo, tema, curva, scanlines, FPS e temperatura, modo Zaparoo,
  reindexar, atualização, sobre, informações técnicas, desligar.
- Pasta da rede `smb://retroplay.local/retroplay` com roms, saves, assets e
  bios.
- Atualização pela rede a partir de um endereço configurável
  (`update_url`).
