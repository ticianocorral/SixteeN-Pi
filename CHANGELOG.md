# Changelog

O RetroMachine_OS segue o [Versionamento Semântico](https://semver.org/lang/pt-BR/):
`MAJOR.MINOR.PATCH`.

- **MAJOR**: muda algo que quebra o que já está no cartão (o layout das
  pastas da rede, o formato do `retroplay.cfg`, o que a atualização espera).
- **MINOR**: coisa nova que não quebra nada (tela, opção, tema, console).
- **PATCH**: correção.

A versão fica em `Cargo.toml` (`[workspace.package] version`), aparece no
boot, em Configurações → Sobre e em Informações técnicas, e é a que a
atualização compara. Cada versão publicada ganha uma tag `vX.Y.Z`.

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
