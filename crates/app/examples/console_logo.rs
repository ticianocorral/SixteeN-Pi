//! Prepara a logo de um console para o fundo escuro do sistema: o que é
//! preto ou cinza (texto) vira claro, as cores (o vermelho da Nintendo)
//! ficam, e a margem transparente é cortada.
//!
//! cargo run --example console_logo -- entrada.png saida.png [--keep]
//! cargo run --example console_logo -- entrada.png saida.png --light-below Y
//!
//! `--keep`: só corta a margem, sem clarear (logo que já tem o texto claro
//! dentro de uma placa escura, como a do Genesis).
//!
//! `--light-below Y`: a versão para fundo claro (a faixa do cabeçalho da
//! lista) de uma logo já pronta para o escuro: o cinza claro abaixo da
//! linha `Y` (o texto solto, como o "ENTERTAINMENT SYSTEM" do NES) fica
//! escuro; acima (dentro do oval da Nintendo) e as cores ficam.

use image::{GenericImageView, Rgba, RgbaImage};

/// O claro do texto do sistema (`pal::LIGHT` do anos 90).
const LIGHT: [u8; 3] = [0xE6, 0xE5, 0xEA];
/// O escuro do texto sobre a faixa clara (`pal::INK` do anos 90).
const INK: [u8; 3] = [0x26, 0x25, 0x2B];

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    anyhow::ensure!((2..=4).contains(&a.len()), "uso: entrada.png saida.png [--keep | --light-below Y]");
    let img = image::open(&a[0])?.to_rgba8();
    if a.get(2).is_some_and(|s| s == "--light-below") {
        let below: u32 = a.get(3).ok_or_else(|| anyhow::anyhow!("--light-below precisa da linha"))?.parse()?;
        let mut out = img.clone();
        for (_, y, p) in out.enumerate_pixels_mut() {
            let [r, g, b, al] = p.0;
            let (mx, mn) = (r.max(g).max(b) as i32, r.min(g).min(b) as i32);
            if y > below && al >= 8 && mx - mn < 40 {
                p.0 = [INK[0], INK[1], INK[2], al];
            }
        }
        out.save(&a[1])?;
        println!("{} → {} (claro abaixo de {below})", a[0], a[1]);
        return Ok(());
    }
    let keep = a.get(2).is_some_and(|s| s == "--keep");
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
