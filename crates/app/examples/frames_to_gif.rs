//! Junta quadros capturados (`retroplay play --shot x.bmp --seq N`) num GIF,
//! recortando e reduzindo, para ver uma animação sem gravar a tela.
//!
//! cargo run --example frames_to_gif -- saida.gif ESCALA x0 y0 w h quadro-00.bmp quadro-01.bmp ...

use std::fs::File;

use image::codecs::gif::{GifEncoder, Repeat};
use image::{imageops::FilterType, Delay, Frame};

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    anyhow::ensure!(a.len() >= 7, "uso: saida.gif ESCALA x0 y0 w h quadros...");
    let scale: f32 = a[1].parse()?;
    let (x0, y0, w, h): (u32, u32, u32, u32) = (a[2].parse()?, a[3].parse()?, a[4].parse()?, a[5].parse()?);
    let mut enc = GifEncoder::new_with_speed(File::create(&a[0])?, 10);
    enc.set_repeat(Repeat::Infinite)?;
    for path in &a[6..] {
        let img = image::open(path)?.crop_imm(x0, y0, w, h);
        let img = img.resize_exact((w as f32 * scale) as u32, (h as f32 * scale) as u32, FilterType::Triangle);
        enc.encode_frame(Frame::from_parts(img.to_rgba8(), 0, 0, Delay::from_numer_denom_ms(50, 1)))?;
    }
    println!("gif: {} ({} quadros)", a[0], a.len() - 6);
    Ok(())
}
