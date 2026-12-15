//! Logos de jogo com letras pretas (RoboCop, True Lies, World Cup 94): no
//! fundo escuro do painel elas somem. Aqui a logo ganha um contorno claro
//! em toda a volta, sem mudar as cores dela. As que já se leem bem (letra
//! clara ou colorida, mesmo com contorno ou sombra preta) ficam iguais.

use image::{Rgba, RgbaImage};

/// A folga em volta da logo, para o contorno caber.
pub const PAD: u32 = 3;
/// A cor do contorno (o claro do sistema, `pal::LIGHT` dos anos 90).
const HALO: [u8; 3] = [0xE6, 0xE5, 0xEA];
/// Canal mais forte abaixo disto: some no fundo (cinza chumbo, 0x2F).
const DARK: u8 = 95;
/// Canal mais forte acima disto: dá para ler.
const BRIGHT: u8 = 125;
/// Raio da vizinhança em que se procura algo claro em volta do escuro.
const NEAR: i32 = 5;
/// Com menos disto de pixels claros em volta, o escuro é letra, e não
/// contorno ou sombra de uma letra clara.
const BRIGHT_SHARE: f32 = 0.3;
/// A parte da logo que precisa sumir no fundo para ela ganhar contorno.
const LOST_SHARE: f32 = 0.18;

/// Quanto da logo (0 a 1) some num fundo escuro: pixels escuros sem quase
/// nada claro em volta.
pub fn lost_share(img: &RgbaImage) -> f32 {
    let (w, h) = (img.width() as i32, img.height() as i32);
    let peak = |p: &Rgba<u8>| p[0].max(p[1]).max(p[2]);
    // (cheios, claros) acumulados, para contar uma vizinhança em O(1).
    let stride = (w + 1) as usize;
    let mut sum = vec![(0i32, 0i32); stride * (h + 1) as usize];
    for (x, y, p) in img.enumerate_pixels() {
        let i = (y as usize + 1) * stride + x as usize + 1;
        let solid = p[3] >= 128;
        let (a, b, c) = (sum[i - 1], sum[i - stride], sum[i - stride - 1]);
        sum[i] = (a.0 + b.0 - c.0 + solid as i32, a.1 + b.1 - c.1 + (solid && peak(p) > BRIGHT) as i32);
    }
    let total = sum[sum.len() - 1].0;
    if total == 0 {
        return 0.0;
    }
    let lost = img
        .enumerate_pixels()
        .filter(|(_, _, p)| p[3] >= 128 && peak(p) < DARK)
        .filter(|&(x, y, _)| {
            let (x, y) = (x as i32, y as i32);
            let (x0, x1) = ((x - NEAR).max(0) as usize, (x + NEAR + 1).min(w) as usize);
            let (y0, y1) = ((y - NEAR).max(0) as usize, (y + NEAR + 1).min(h) as usize);
            let at = |x: usize, y: usize| sum[y * stride + x];
            let (a, b, c, d) = (at(x1, y1), at(x0, y1), at(x1, y0), at(x0, y0));
            let (solid, bright) = (a.0 - b.0 - c.0 + d.0, a.1 - b.1 - c.1 + d.1);
            (bright as f32) < solid as f32 * BRIGHT_SHARE
        })
        .count();
    lost as f32 / total as f32
}

/// A logo com `PAD` de folga e o contorno claro, ou `None` se ela já se lê
/// bem no escuro. `img` já vem no tamanho da tela.
pub fn outline_dark(img: &RgbaImage) -> Option<RgbaImage> {
    if lost_share(img) < LOST_SHARE {
        return None;
    }
    // O contorno: cada pixel espalha a opacidade dele até ~2 px, com a
    // borda suave.
    let pad = PAD as i32;
    let (ow, oh) = (img.width() + 2 * PAD, img.height() + 2 * PAD);
    let mut halo = vec![0u8; (ow * oh) as usize];
    for (x, y, p) in img.enumerate_pixels().filter(|(_, _, p)| p[3] >= 40) {
        for dy in -pad..=pad {
            for dx in -pad..=pad {
                let k = (2.6 - ((dx * dx + dy * dy) as f32).sqrt()).clamp(0.0, 1.0);
                let o = ((y as i32 + pad + dy) * ow as i32 + x as i32 + pad + dx) as usize;
                halo[o] = halo[o].max((p[3] as f32 * k) as u8);
            }
        }
    }
    // A logo por cima do contorno (alfa não multiplicado).
    Some(RgbaImage::from_fn(ow, oh, |x, y| {
        let under = halo[(y * ow + x) as usize] as f32 / 255.0;
        let inside = x >= PAD && y >= PAD && x < ow - PAD && y < oh - PAD;
        let top = if inside { *img.get_pixel(x - PAD, y - PAD) } else { Rgba([0; 4]) };
        let ta = top[3] as f32 / 255.0;
        let a = ta + under * (1.0 - ta);
        if a <= 0.0 {
            return Rgba([0; 4]);
        }
        let mix = |c: usize| ((top[c] as f32 * ta + HALO[c] as f32 * under * (1.0 - ta)) / a).round() as u8;
        Rgba([mix(0), mix(1), mix(2), (a * 255.0).round() as u8])
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLEAR: Rgba<u8> = Rgba([0; 4]);
    const BLACK: Rgba<u8> = Rgba([0, 0, 0, 255]);
    const YELLOW: Rgba<u8> = Rgba([250, 220, 0, 255]);

    /// Barras de 8 px ("letras") da cor dada, com contorno preto de 2 px.
    fn bars(fill: Rgba<u8>) -> RgbaImage {
        RgbaImage::from_fn(96, 40, |x, y| match (x % 24, y) {
            (8..=15, 8..=31) => fill,
            (6..=17, 6..=33) => BLACK,
            _ => CLEAR,
        })
    }

    #[test]
    fn black_letters_get_a_light_outline() {
        let out = outline_dark(&bars(BLACK)).expect("preta: ganha contorno");
        assert_eq!(out.dimensions(), (96 + 2 * PAD, 40 + 2 * PAD));
        // Logo à esquerda da letra, claro; a letra continua preta; longe
        // dela, transparente.
        assert_eq!(out.get_pixel(5 + PAD, 20 + PAD).0, [HALO[0], HALO[1], HALO[2], 255]);
        assert_eq!(*out.get_pixel(12 + PAD, 20 + PAD), BLACK);
        assert_eq!(out.get_pixel(0, 0)[3], 0);
    }

    #[test]
    fn colored_letters_with_black_outline_stay_as_they_are() {
        assert!(outline_dark(&bars(YELLOW)).is_none());
        assert!(outline_dark(&RgbaImage::new(10, 10)).is_none());
    }
}
