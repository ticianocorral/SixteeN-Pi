//! `retroplay splash <imagem>`: a tela de boot direto no framebuffer do
//! Linux (`/dev/fb0`), o mais cedo possível no boot, sem SDL e sem GPU.
//! A imagem é o próprio boot do RetroMachine_OS capturado no Mac; quando o app
//! abre com `--from-splash`, ele continua a animação desse quadro.

use std::path::Path;

use anyhow::{bail, Context, Result};
use image::RgbaImage;

/// Converte a imagem para o formato do framebuffer: 16 bits (RGB565) ou 32
/// bits (XRGB8888 little-endian), com `stride` bytes por linha. A imagem é
/// centrada; o resto fica preto.
pub fn to_fb(img: &RgbaImage, width: u32, height: u32, bpp: u32, stride: usize) -> Vec<u8> {
    let mut out = vec![0u8; stride * height as usize];
    let (iw, ih) = img.dimensions();
    let ox = (width as i64 - iw as i64) / 2;
    let oy = (height as i64 - ih as i64) / 2;
    for y in 0..height as i64 {
        let sy = y - oy;
        if sy < 0 || sy >= ih as i64 {
            continue;
        }
        for x in 0..width as i64 {
            let sx = x - ox;
            if sx < 0 || sx >= iw as i64 {
                continue;
            }
            let [r, g, b, _] = img.get_pixel(sx as u32, sy as u32).0;
            let o = y as usize * stride;
            if bpp == 16 {
                let v = ((r as u16 >> 3) << 11) | ((g as u16 >> 2) << 5) | (b as u16 >> 3);
                out[o + x as usize * 2..o + x as usize * 2 + 2].copy_from_slice(&v.to_le_bytes());
            } else {
                let i = o + x as usize * 4;
                out[i..i + 4].copy_from_slice(&[b, g, r, 0xFF]);
            }
        }
    }
    out
}

fn read_sys(name: &str) -> Result<String> {
    let p = format!("/sys/class/graphics/fb0/{name}");
    Ok(std::fs::read_to_string(&p).with_context(|| format!("lendo {p}"))?.trim().to_string())
}

pub fn run(path: &Path) -> Result<()> {
    let (w, h) = {
        let v = read_sys("virtual_size")?;
        let (w, h) = v.split_once(',').context("virtual_size sem vírgula")?;
        (w.trim().parse::<u32>()?, h.trim().parse::<u32>()?)
    };
    let bpp: u32 = read_sys("bits_per_pixel")?.parse()?;
    let stride: usize = read_sys("stride")?.parse()?;
    if bpp != 16 && bpp != 32 {
        bail!("framebuffer de {bpp} bits não suportado");
    }
    let img = image::open(path).with_context(|| format!("abrindo {}", path.display()))?;
    // A imagem é 1280×720; se a tela for maior (1080p), amplia igual em x e y.
    let img = if img.width() != w || img.height() != h {
        let k = (w as f32 / img.width() as f32).min(h as f32 / img.height() as f32);
        img.resize((img.width() as f32 * k) as u32, (img.height() as f32 * k) as u32, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let bytes = to_fb(&img.to_rgba8(), w, h, bpp, stride);
    std::fs::write("/dev/fb0", bytes).context("escrevendo em /dev/fb0")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_and_centers() {
        let mut img = RgbaImage::new(2, 1);
        img.put_pixel(0, 0, image::Rgba([255, 0, 0, 255]));
        img.put_pixel(1, 0, image::Rgba([0, 0, 255, 255]));
        // Tela 4×1 de 32 bits: imagem no meio (x = 1 e 2).
        let fb = to_fb(&img, 4, 1, 32, 16);
        assert_eq!(&fb[0..4], &[0, 0, 0, 0]);
        assert_eq!(&fb[4..8], &[0, 0, 255, 255]); // vermelho em BGRX
        assert_eq!(&fb[8..12], &[255, 0, 0, 255]); // azul
        // 16 bits: vermelho puro = 0xF800.
        let fb = to_fb(&img, 2, 1, 16, 4);
        assert_eq!(u16::from_le_bytes([fb[0], fb[1]]), 0xF800);
        assert_eq!(u16::from_le_bytes([fb[2], fb[3]]), 0x001F);
    }
}
