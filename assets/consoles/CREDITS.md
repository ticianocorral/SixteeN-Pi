# Fotos dos consoles

Todas de **Evan-Amos**, em **domínio público**, do Wikimedia Commons. Recortadas
(fundo removido) e reduzidas com `cargo run --example console_art`.

| Arquivo | Original |
| --- | --- |
| `nes.png` | [Nintendo-Entertainment-System-NES-Console-FL.jpg](https://commons.wikimedia.org/wiki/File:Nintendo-Entertainment-System-NES-Console-FL.jpg) |
| `snes.png` | [Nintendo-Super-NES-Console-FL.jpg](https://commons.wikimedia.org/wiki/File:Nintendo-Super-NES-Console-FL.jpg) |
| `psx.png` | [Sony-PlayStation-5501-Console-FL.jpg](https://commons.wikimedia.org/wiki/File:Sony-PlayStation-5501-Console-FL.jpg) |
| `genesis.png` | [Sega-Genesis-Mod1-Bare-criscoedit.png](https://commons.wikimedia.org/wiki/File:Sega-Genesis-Mod1-Bare-criscoedit.png) (Evan-Amos, editada) |

`gameboy.png` e as logos `extras_logo*.png` vêm da instalação do Pi (linha 2.x), sem fonte registrada aqui: confirme a origem antes de redistribuir.

Para usar outras fotos, ponha um PNG com fundo transparente em
`~/dados/assets/consoles/<nes|snes|psx|genesis>.png` no Pi (a logo: `<console>_logo.png`).

# Logos dos consoles

Logos de texto (versões americanas), **domínio público** no Wikimedia
Commons (não passam do limiar de originalidade; continuam marcas
registradas dos donos). O preto do texto virou claro para o fundo escuro (o Genesis ficou como é:
placa preta com letras brancas) e a margem foi cortada, com
`cargo run --example console_logo`.

| Arquivo | Original |
| --- | --- |
| `nes_logo.png` | [NES logo.svg](https://commons.wikimedia.org/wiki/File:NES_logo.svg) |
| `snes_logo.png` | [Super Nintendo Entertainment System logo.svg](https://commons.wikimedia.org/wiki/File:Super_Nintendo_Entertainment_System_logo.svg) |
| `psx_logo.png` | [PlayStation logo and wordmark.svg](https://commons.wikimedia.org/wiki/File:PlayStation_logo_and_wordmark.svg) |
| `nes_logo_light.png` | a `nes_logo.png` para a faixa clara do cabeçalho da lista: o "ENTERTAINMENT SYSTEM" escuro (`console_logo --light-below 205`) |
| `genesis_logo.png` | [Sega genesis logo.svg](https://commons.wikimedia.org/wiki/File:Sega_genesis_logo.svg) |
