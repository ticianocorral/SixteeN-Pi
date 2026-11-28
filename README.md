# Tubo

Sistema de videogame para o Raspberry Pi 3 B+: NES, SNES, PSX e Genesis numa
TV de tubo simulada, com o sinal de cada console como era na época. Liga e
cai direto na lista de jogos. Projeto pessoal, sem fins comerciais.

"Tubo" é nome provisório. O plano está em [`docs/plano.md`](docs/plano.md).

**Status:** esqueleto. O crate `tubo-domain` já tem consoles, sinal por
console, catálogo de ROMs, `tubo.cfg`, atalho de saída e o encaixe da capa.
Tela, tubo e cores entram na Fase 0.

## Compilar

```bash
cargo build && cargo test
```

```bash
cargo run -- caminho/da/pasta/de/jogos
```

A pasta de jogos tem uma subpasta por console: `nes/`, `snes/`, `psx/`,
`genesis/` (e `bios/` para o PSX). ROMs, BIOS e cores nunca vão para o
repositório.

## Família

Irmão do [SixteeN](../sixteen) (SNES) e do [PolystnX](../PolystnX) (PSX):
reaproveita deles o filtro blargg, os looks do tubo, as capas e as infos.
