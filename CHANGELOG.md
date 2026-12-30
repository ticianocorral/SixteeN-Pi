# Changelog

O SixteeN Pi (antes RetroMachine_OS) segue o [Versionamento Semântico](https://semver.org/lang/pt-BR/):
`MAJOR.MINOR.PATCH`.

- **MAJOR**: muda algo que quebra o que já está no cartão (o layout das
  pastas da rede, o formato do `retroplay.cfg`, o que a atualização espera).
- **MINOR**: coisa nova que não quebra nada (tela, opção, console).
- **PATCH**: correção.

A versão fica em `Cargo.toml` (`[workspace.package] version`), aparece no
boot, em Configurações → Sobre e em Informações técnicas, e é a que a
atualização compara. Cada versão publicada ganha uma tag `vX.Y.Z`.

As versões de desenvolvimento, até a 4.8.2, estão no histórico do git. A
numeração recomeçou aqui: um Pi com uma versão 4.x acha que a 1.0.0 é mais
velha e não se atualiza pela rede. Nele, instale uma vez pelo
`scripts/deploy-pi.sh` ou grave a imagem.

## [1.0.0] — 2026-12-30

Primeira versão publicada: Super Nintendo no Raspberry Pi 3 B+, ligando direto na lista de jogos.

- Lista com capa, contracapa, nota da IGDB, tempo do HowLongToBeat e o seu
  próprio tempo. B joga, X abre o histórico, A abre o manual, Y vira a capa e
  R2 abre os screenshots.
- Histórico de cada jogo: primeira execução, horas, últimas partidas e o
  carimbo de zerado.
- O cartucho desce até encaixar, o console liga e, numa TV larga, fica ao lado
  do jogo.
- Opções durante o jogo (L2 + R2 + SELECT): 4 estados salvos e 8 screenshots
  por jogo, e o manual.
- A bateria do cartucho vai para o cartão SD assim que muda. Carregar um
  estado não troca o save por um mais velho, a não ser nos jogos que usam a
  mesma memória para o save e para o jogo (SimCity, por exemplo).
- Saída em 1080p (720p nas TVs sem 1080p a 60 Hz), com a curva do tubo e as
  linhas de varredura opcionais.
- Wi-Fi e senha do SSH pela TV, pasta na rede local, atualização pela rede e
  cartões NFC (Zaparoo).
- Saves de NES, Mega Drive e Game Boy de um cartão antigo continuam nele, mas
  esses jogos não aparecem mais.
