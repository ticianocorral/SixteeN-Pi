//! Prepara a logo de um console para o fundo escuro do sistema: o que é
//! preto ou cinza (texto) vira claro, as cores (o vermelho da Nintendo)
//! ficam, e a margem transparente é cortada.
//!
//! cargo run --example console_logo -- entrada.png saida.png [--keep]
//!
//! `--keep`: só corta a margem, sem clarear (logo que já tem o texto claro
//! dentro de uma placa escura, como a do Genesis).

use image::{GenericImageView, Rgba, RgbaImage};

/// O claro do texto do sistema (`pal::LIGHT` do anos 90).
const LIGHT: [u8; 3] = [0xE6, 0xE5, 0xEA];

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    anyhow::ensure!(a.len() == 2 || a.len() == 3, "uso: entrada.png saida.png [--keep]");
    let keep = a.get(2).is_some_and(|s| s == "--keep");
    let img = image::open(&a[0])?.to_rgba8();
    let (w, h) = img.dimensions();
    let mut out = RgbaImage::new(w, h);
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for (x, y, p) in img.enumerate_pixels() {
        let [r, g, b, al] = p.0;
        if al < 8 {
            continue;
        }
        let (mx, mn) = (r.max(g).max(b) as i32, r.min(g).min(b) as i32);
        // Pouca saturação = preto/cinza do texto: vira o claro, mantendo a
        // transparência da borda (anti-aliasing).
        let px = if mx - mn < 40 && !keep { [LIGHT[0], LIGHT[1], LIGHT[2], al] } else { [r, g, b, al] };
        out.put_pixel(x, y, Rgba(px));
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x);
        y1 = y1.max(y);
    }
    anyhow::ensure!(x1 >= x0 && y1 >= y0, "imagem vazia");
    let cropped = out.view(x0, y0, x1 - x0 + 1, y1 - y0 + 1).to_image();
    cropped.save(&a[1])?;
    println!("{} → {} ({}x{})", a[0], a[1], cropped.width(), cropped.height());
    Ok(())
}
