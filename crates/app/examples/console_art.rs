//! Prepara as fotos dos consoles para a tela de escolha: tira o fundo branco
//! (preenchendo a partir das bordas, então o branco DENTRO do console fica),
//! corta a sobra transparente e reduz para caber em 460×380.
//!
//! cargo run --example console_art -- <entrada> <saida.png>

use image::{imageops::FilterType, Rgba, RgbaImage};
use std::collections::VecDeque;

const MAX: (u32, u32) = (460, 380);

/// Quão "fundo" é um pixel: 1 = branco puro, 0 = não é fundo.
fn whiteness(p: &Rgba<u8>) -> f32 {
    let [r, g, b, a] = p.0;
    if a < 10 {
        return 1.0;
    }
    let min = r.min(g).min(b) as f32;
    let max = r.max(g).max(b) as f32;
    if max - min > 18.0 {
        return 0.0; // tem cor: é o console
    }
    ((min - 215.0) / 30.0).clamp(0.0, 1.0)
}

fn cut_background(img: &mut RgbaImage) {
    let (w, h) = img.dimensions();
    let mut seen = vec![false; (w * h) as usize];
    let mut q = VecDeque::new();
    for x in 0..w {
        q.push_back((x, 0));
        q.push_back((x, h - 1));
    }
    for y in 0..h {
        q.push_back((0, y));
        q.push_back((w - 1, y));
    }
    while let Some((x, y)) = q.pop_front() {
        let i = (y * w + x) as usize;
        if seen[i] {
            continue;
        }
        seen[i] = true;
        let p = *img.get_pixel(x, y);
        let k = whiteness(&p);
        if k <= 0.0 {
            continue;
        }
        let a = ((1.0 - k) * p.0[3] as f32) as u8;
        img.put_pixel(x, y, Rgba([p.0[0], p.0[1], p.0[2], a]));
        // Só segue espalhando por pixels bem brancos (borda suave para).
        if k >= 0.6 {
            if x > 0 {
                q.push_back((x - 1, y));
            }
            if x + 1 < w {
                q.push_back((x + 1, y));
            }
            if y > 0 {
                q.push_back((x, y - 1));
            }
            if y + 1 < h {
                q.push_back((x, y + 1));
            }
        }
    }
}

fn crop_to_content(img: &RgbaImage) -> RgbaImage {
    let (w, h) = img.dimensions();
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for (x, y, p) in img.enumerate_pixels() {
        if p.0[3] > 16 {
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
    }
    if x1 < x0 {
        return img.clone();
    }
    image::imageops::crop_imm(img, x0, y0, x1 - x0 + 1, y1 - y0 + 1).to_image()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [input, output] = args.as_slice() else {
        eprintln!("uso: console_art <entrada> <saida.png>");
        std::process::exit(2);
    };
    let mut img = image::open(input).expect("abrir imagem").to_rgba8();
    // Reduz primeiro (rápido), recorta depois na resolução de trabalho.
    let work = 1200;
    if img.width() > work {
        let h = img.height() * work / img.width();
        img = image::imageops::resize(&img, work, h, FilterType::Triangle);
    }
    cut_background(&mut img);
    let img = crop_to_content(&img);
    let (w, h) = retroplay_domain::fit_without_upscale(img.dimensions(), MAX);
    let img = image::imageops::resize(&img, w, h, FilterType::Lanczos3);
    img.save(output).expect("gravar png");
    println!("{output}: {w}x{h}");
}
