//! O console em que o cartucho entra: o mesmo do SixteeN do PC, visto de
//! frente, com a boca do slot em cima, a logo e o LED no meio, e POWER,
//! EJETAR e RESET embaixo (o `draw_console_face` de lá).
//!
//! O corpo é pintado uma vez por tamanho, com as bordas suaves, e vira uma
//! textura só: no Pi cada quadro da animação desenha uma imagem, e não
//! dezenas de pedaços. As medidas são as do desenho original, um console de
//! 280 de largura; `front` é a borda da frente da boca, onde o cartucho some.

use crate::paint::{icons, Align, Painter};
use image::{Rgba, RgbaImage};
use sdl3::pixels::Color;

/// A largura do console, na medida do desenho.
pub const WIDTH: f32 = 280.0;
/// A largura do cartucho deitado encaixado.
pub const CART_W: f32 = 245.0;
/// Da borda da frente da boca até a base do console.
pub const BELOW: f32 = 130.0;
/// Da borda da frente da boca até o topo do console.
pub const ABOVE: f32 = 18.0;

/// A borda da frente da boca, no desenho.
const FRONT: f32 = 84.0;
/// O pedaço do desenho que a textura cobre (x, y, largura, altura): o corpo
/// e a sombra em volta.
const AREA: (f32, f32, f32, f32) = (-8.0, 64.0, 296.0, 162.0);

const BODY: u32 = 0xC9C8CD;
const BODY_HI: u32 = 0xE2E1E5;
const LINE: u32 = 0x8E8D96;
const WELL: u32 = 0xA3A2AA;
/// Onde começam os poços de POWER e RESET.
const WELLS: [f32; 2] = [12.0, 174.0];

fn rgb(x: u32) -> Color {
    Color::RGB((x >> 16) as u8, (x >> 8) as u8, x as u8)
}

/// O corpo do console sendo pintado: `k` pixels por unidade do desenho.
struct Face {
    img: RgbaImage,
    k: f32,
}

impl Face {
    /// Um retângulo de cantos `r`, com a cor indo de `top` a `bottom`.
    #[allow(clippy::too_many_arguments)]
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, top: u32, bottom: u32, alpha: f32) {
        let k = self.k;
        let (x, y, w, h, r) = ((x - AREA.0) * k, (y - AREA.1) * k, w * k, h * k, r * k);
        // Os retos caem em pixels inteiros (e nenhum some): linhas nítidas.
        let (x, y, w, h) = if r == 0.0 {
            let (x0, y0) = (x.round(), y.round());
            (x0, y0, ((x + w).round() - x0).max(1.0), ((y + h).round() - y0).max(1.0))
        } else {
            (x, y, w, h)
        };
        let (iw, ih) = self.img.dimensions();
        for py in (y.floor().max(0.0) as u32)..((y + h).ceil() as u32).min(ih) {
            let t = ((py as f32 + 0.5 - y) / h).clamp(0.0, 1.0);
            let mix = |s: u32| {
                let (a, b) = ((top >> s & 0xFF) as f32, (bottom >> s & 0xFF) as f32);
                a + (b - a) * t
            };
            let c = [mix(16), mix(8), mix(0)];
            for px in (x.floor().max(0.0) as u32)..((x + w).ceil() as u32).min(iw) {
                // A distância até a borda: meio pixel dela suaviza o canto.
                let dx = (px as f32 + 0.5 - (x + w / 2.0)).abs() - (w / 2.0 - r);
                let dy = (py as f32 + 0.5 - (y + h / 2.0)).abs() - (h / 2.0 - r);
                let d = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - r;
                over(self.img.get_pixel_mut(px, py), c, (0.5 - d).clamp(0.0, 1.0) * alpha);
            }
        }
    }

    fn fill(&mut self, x: f32, y: f32, w: f32, h: f32, c: u32) {
        self.rect(x, y, w, h, 0.0, c, c, 1.0);
    }

    fn dot(&mut self, cx: f32, cy: f32, r: f32, c: u32, alpha: f32) {
        self.rect(cx - r, cy - r, 2.0 * r, 2.0 * r, r, c, c, alpha);
    }

    /// POWER e RESET: a chave roxa no poço. Em cima = ligada ou apertada.
    fn switch(&mut self, x: f32, up: bool, lit: bool) {
        self.rect(x, 155.0, 94.0, 48.0, 9.0, 0xFFFFFF, 0xFFFFFF, 0.5);
        self.rect(x, 154.0, 94.0, 48.0, 9.0, WELL, WELL, 1.0);
        self.rect(x + 6.0, 154.0, 82.0, 2.0, 0.0, 0, 0, 0.3);
        let (y, [top, bottom, shadow, hi]) = (
            key_y(up),
            if lit { [0x7266C9, 0x5446A8, 0x362A7A, 0x9C92E6] } else { [0x686296, 0x4E487A, 0x302C54, 0x8A84B8] },
        );
        self.rect(x + 4.0, y + 2.0, 86.0, 28.0, 7.0, shadow, shadow, 1.0);
        self.rect(x + 4.0, y, 86.0, 28.0, 7.0, top, bottom, 1.0);
        self.fill(x + 9.0, y, 76.0, 1.0, hi);
    }
}

/// Pinta `c` por cima do pixel, com a opacidade `a`.
fn over(px: &mut Rgba<u8>, c: [f32; 3], a: f32) {
    if a <= 0.0 {
        return;
    }
    let below = px[3] as f32 / 255.0 * (1.0 - a);
    let out = a + below;
    for (p, c) in px.0.iter_mut().zip(c) {
        *p = ((c * a + *p as f32 * below) / out).round() as u8;
    }
    px[3] = (out * 255.0).round() as u8;
}

fn key_y(up: bool) -> f32 {
    if up { 157.0 } else { 171.0 }
}

/// O corpo inteiro, menos a borda da frente da boca (ver `lip`) e as letras.
fn paint(w: u32, h: u32, on: bool) -> RgbaImage {
    let mut f = Face { img: RgbaImage::new(w, h), k: w as f32 / AREA.2 };
    // A sombra na mesa, some para fora.
    for i in 0..6 {
        let grow = 6.0 - i as f32;
        f.rect(-grow, 200.0 - grow, 280.0 + 2.0 * grow, 14.0 + grow * 2.4, grow, 0, 0, 0.06);
    }
    f.fill(0.0, 66.0, 280.0, 148.0, BODY);
    f.fill(0.0, 66.0, 280.0, 3.0, BODY_HI);
    f.fill(0.0, 208.0, 280.0, 6.0, 0x9897A0);
    // A boca: a moldura de trás e o fundo escuro.
    f.fill(17.0, 71.0, 246.0, 26.0, WELL);
    f.fill(20.0, 74.0, 240.0, 20.0, 0x0C0C0F);
    // O LED.
    if on {
        f.dot(255.5, 115.5, 8.0, 0xFF3B30, 0.24);
    }
    f.dot(255.5, 115.5, 3.5, if on { 0xFF3B30 } else { 0x5E2B28 }, 1.0);
    // A linha do painel, com a faixa do EJETAR no meio.
    f.fill(0.0, 146.0, 280.0, 1.0, LINE);
    f.fill(114.0, 146.0, 52.0, 62.0, 0xB4B3BA);
    f.fill(114.0, 146.0, 1.0, 62.0, LINE);
    f.fill(165.0, 146.0, 1.0, 62.0, LINE);
    f.rect(119.0, 169.0, 42.0, 18.0, 3.0, WELL, WELL, 1.0);
    f.rect(121.0, 169.0, 38.0, 1.0, 0.0, 0xFFFFFF, 0xFFFFFF, 0.45);
    f.rect(120.0, 185.0, 40.0, 2.0, 0.0, 0, 0, 0.18);
    f.switch(WELLS[0], on, true);
    f.switch(WELLS[1], false, on);
    f.img
}

/// O console sem a borda da frente da boca: o cartucho vem por cima dele e,
/// por cima do cartucho, `lip`. `k`: pixels por unidade do desenho; `on`:
/// ligado (POWER em cima e o LED aceso).
pub fn body(p: &mut Painter, cx: f32, front: f32, k: f32, on: bool) {
    p.transform(Some((k, WIDTH / 2.0, FRONT, cx, front)));
    let name = if on { "console:on" } else { "console:off" };
    p.painted(name, AREA.0, AREA.1, AREA.2, AREA.3, |w, h| paint(w, h, on));
    // A logo impressa no plástico, um pouco apagada.
    p.embedded(icons::LOGO_GRAY_WORD, 18.0, 111.0, 76.0, 20.0);
    p.fill(18.0, 111.0, 76.0, 20.0, Color::RGBA(0xC9, 0xC8, 0xCD, 51));
    p.mid("EJETAR", 8.0, 140.0, 177.5, rgb(0x5F5E67), Align::Center);
    p.mid("POWER", 11.5, WELLS[0] + 47.0, key_y(on) + 14.0, rgb(0xD8D2FF), Align::Center);
    let ink = rgb(if on { 0xD8D2FF } else { 0xACA6CE });
    let (x, y) = (WELLS[1] + 47.0, key_y(false) + 14.0);
    p.mid("RESET", 11.5, x - 6.0, y, ink, Align::Center);
    // O triângulo do RESET não existe na fonte.
    p.poly(&[(x + 16.0, y + 3.0), (x + 19.5, y - 3.0), (x + 23.0, y + 3.0)], ink);
    p.transform(None);
}

/// A borda da frente da boca, por cima do cartucho.
pub fn lip(p: &mut Painter, cx: f32, front: f32, k: f32) {
    p.transform(Some((k, WIDTH / 2.0, FRONT, cx, front)));
    p.fill(17.0, FRONT, 246.0, 13.0, rgb(0xB5B4BB));
    p.fill(17.0, FRONT, 246.0, 1.0, rgb(BODY_HI));
    p.fill(17.0, 97.0, 246.0, 1.0, rgb(LINE));
    p.transform(None);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// O pixel do desenho em (x, y), num console pintado em tamanho natural.
    fn at(img: &RgbaImage, x: f32, y: f32) -> [u8; 4] {
        img.get_pixel((x - AREA.0) as u32, (y - AREA.1) as u32).0
    }

    #[test]
    fn the_led_and_the_power_key_follow_the_cartridge() {
        let (w, h) = (AREA.2 as u32, AREA.3 as u32);
        let (on, off) = (paint(w, h, true), paint(w, h, false));
        assert_eq!(at(&on, 255.0, 115.0), [0xFF, 0x3B, 0x30, 255]);
        assert_eq!(at(&off, 255.0, 115.0), [0x5E, 0x2B, 0x28, 255]);
        // Ligado, a chave sobe e aparece o fundo do poço embaixo dela.
        assert_eq!(at(&on, 59.0, 195.0), [0xA3, 0xA2, 0xAA, 255]);
        assert_ne!(at(&off, 59.0, 195.0), [0xA3, 0xA2, 0xAA, 255]);
        // Fora do console, transparente.
        assert_eq!(at(&on, -7.0, 70.0)[3], 0);
    }
}
