# Avisos de terceiros

O código do SixteeN Pi é [MIT](LICENSE). O projeto é pessoal, gratuito e sem
fins comerciais, e **não distribui ROMs, BIOS, capas nem fotos de cartucho**.

A imagem para o cartão (`sixteen-pi-X.Y.Z.img.xz`) junta programas de outras
pessoas, cada um com a sua licença. Os textos vão nela em
`~/retroplay/licenses/` e estão em [`packaging/pi/licenses/`](packaging/pi/licenses/).

| O quê | Licença | Fonte |
| --- | --- | --- |
| snes9x (core libretro) | própria, **só uso não comercial** | <https://github.com/libretro/snes9x> |
| PicoDrive (core libretro) | própria, **só uso não comercial** | <https://github.com/libretro/picodrive> |
| FCEUmm (core libretro) | GPL-2.0 | <https://github.com/libretro/libretro-fceumm> |
| Gambatte (core libretro) | GPL-2.0 | <https://github.com/libretro/gambatte-libretro> |
| Zaparoo Core 2.24.0 | GPL-3.0 | <https://github.com/ZaparooProject/zaparoo-core/tree/v2.24.0> |
| Raspberry Pi OS Lite (Debian 12) | várias, em `/usr/share/doc/*/copyright` | <https://www.raspberrypi.com/software/operating-systems/> |

Os cores são compilados do código oficial, sem mudança, nos commits fixados em
[`scripts/build-cores.sh`](scripts/build-cores.sh). Por causa do snes9x e do PicoDrive, **a imagem não pode ser
vendida nem ir junto de um produto pago**.

No binário `retroplay` e no repositório:

| O quê | Licença |
| --- | --- |
| [SDL3](https://www.libsdl.org/) | zlib |
| [Varela Round](https://fonts.google.com/specimen/Varela+Round) | SIL OFL 1.1 ([texto](crates/app/assets/fonts/OFL.txt)) |
| Sons do cartucho (Pixabay) | [créditos](crates/app/assets/sfx/CREDITS.md) |
| Ícones e o selo do Zaparoo | [créditos](crates/app/assets/icons/CREDITS.md) |
| Fotos e logos dos consoles | domínio público, [créditos](assets/consoles/CREDITS.md) |
| Crates Rust | MIT, Apache-2.0, zlib ou BSD, listadas no `Cargo.lock` |

Nomes e logos de consoles e jogos são marcas dos seus donos. O SixteeN Pi não
tem ligação com eles. As capas e os jogos nas capturas da página pertencem
aos seus donos.
