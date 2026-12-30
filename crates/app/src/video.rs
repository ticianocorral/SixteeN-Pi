//! A imagem do jogo na tela: quadro do core → RGB565 → textura com bilinear
//! (uma passada só, direto para a tela) → reta, ou na malha com a curva
//! (barril) do tubo do SixteeN (opção). Por cima, opcional, scanlines bem
//! suaves: uma textura de 1 px de largura com duas linhas por linha do core
//! (uma clara, uma um pouco escura), esticada com bilinear sobre a imagem
//! (e na mesma malha da curva). É um retângulo a mais na GPU e nada na CPU.
//! Sem filtro RF (saiu na 1.9.0: o blargg custava ~7 ms por quadro na CPU),
//! vinheta nem brilho do vidro. As telas do sistema vão retas, sem efeito.

use anyhow::{anyhow, Result};
use sdl3::pixels::{Color, FColor, PixelFormat as SdlFormat};
use sdl3::render::{BlendMode, FPoint, FRect, ScaleMode, Texture, Vertex, WindowCanvas};
use retroplay_domain::crt::{build_crt_mesh, edge_feather, CrtMesh, EDGE_FEATHER_PX};
use retroplay_domain::{AspectMode, Signal};
use retroplay_emulation::{Frame, PixelFormat};

/// O retângulo da imagem do jogo dentro da saída: 4:3 centralizado com
/// barras, ou a saída toda.
pub fn game_rect(out_w: u32, out_h: u32, aspect: AspectMode) -> (i32, i32, u32, u32) {
    match aspect {
        AspectMode::Stretched => (0, 0, out_w, out_h),
        AspectMode::FourThree | AspectMode::FourThreeConsole => {
            let w = (out_h * 4 / 3).min(out_w);
            let h = (w * 3 / 4).min(out_h);
            let x = if aspect == AspectMode::FourThreeConsole { 0 } else { (out_w - w) / 2 };
            (x as i32, ((out_h - h) / 2) as i32, w, h)
        }
    }
}

/// Converte um quadro do core direto para RGBX32 (bytes R, G, B, X), o
/// formato nativo do GLES2. O SDL não tem RGB565 no GLES2: com textura
/// RGB565 ele convertia cada quadro de novo na CPU (e o XRGB8888 passava
/// por duas conversões, perdendo cor). Agora é uma passada só, escrita
/// direto na memória da textura.
fn to_rgbx(frame: &Frame, dst: &mut [u8], dst_pitch: usize) {
    let (w, h) = (frame.width as usize, frame.height as usize);
    let pitch = if frame.pitch == 0 { w * frame.format.bytes_per_pixel() } else { frame.pitch };
    for y in 0..h {
        let Some(src) = frame.pixels.get(y * pitch..y * pitch + w * frame.format.bytes_per_pixel()) else {
            return;
        };
        let Some(out) = dst.get_mut(y * dst_pitch..y * dst_pitch + w * 4) else {
            return;
        };
        match frame.format {
            PixelFormat::Rgb565 => {
                for (o, p) in out.as_chunks_mut::<4>().0.iter_mut().zip(src.as_chunks::<2>().0) {
                    let p = u16::from_le_bytes(*p);
                    let (r, g, b) = ((p >> 11) as u8 & 0x1F, (p >> 5) as u8 & 0x3F, p as u8 & 0x1F);
                    *o = [(r << 3) | (r >> 2), (g << 2) | (g >> 4), (b << 3) | (b >> 2), 255];
                }
            }
            PixelFormat::Rgb1555 => {
                for (o, p) in out.as_chunks_mut::<4>().0.iter_mut().zip(src.as_chunks::<2>().0) {
                    let p = u16::from_le_bytes(*p);
                    let (r, g, b) = ((p >> 10) as u8 & 0x1F, (p >> 5) as u8 & 0x1F, p as u8 & 0x1F);
                    *o = [(r << 3) | (r >> 2), (g << 3) | (g >> 2), (b << 3) | (b >> 2), 255];
                }
            }
            PixelFormat::Xrgb8888 => {
                // Na memória: B, G, R, X.
                for (o, p) in out.as_chunks_mut::<4>().0.iter_mut().zip(src.as_chunks::<4>().0) {
                    *o = [p[2], p[1], p[0], 255];
                }
            }
        }
    }
}

/// Quanto a linha escura da scanline escurece (0–255): "bem suave". Com o
/// bilinear, a imagem fica no máximo ~16% mais escura entre as linhas.
const SCANLINE_ALPHA: u8 = 42;

/// A textura das scanlines para um quadro de `h` linhas: 1 × 2h, linhas
/// pares transparentes e ímpares pretas com `SCANLINE_ALPHA`.
fn scanline_rows(h: u32) -> Vec<u8> {
    (0..h * 2).flat_map(|y| [0, 0, 0, if y % 2 == 1 { SCANLINE_ALPHA } else { 0 }]).collect()
}

/// A imagem é a mesma, pixel por pixel? (São ~115 KB num quadro do SNES:
/// bem menos que converter, subir e desenhar.)
fn same_image(a: &Frame, b: &Frame) -> bool {
    (a.width, a.height, a.pitch, a.format) == (b.width, b.height, b.pitch, b.format) && a.pixels == b.pixels
}

pub struct Video {
    tex: Option<(Texture, u32, u32)>,
    /// O quadro que está na textura, para não subir (nem desenhar) de novo
    /// um igual.
    last: Option<Frame>,
    curve: Curve,
    /// Scanlines ligadas (opção).
    scanlines: bool,
    /// A textura das scanlines e a altura do quadro para a qual foi feita.
    scan: Option<(Texture, u32)>,
}

impl Video {
    /// `curve`: a opção "Curva da tela"; desligada, a imagem vai reta.
    /// `scanlines`: a opção "Scanlines".
    pub fn new(signal: Signal, curve: bool, scanlines: bool) -> Self {
        Video {
            tex: None,
            last: None,
            curve: Curve::new(if curve { signal.warp() } else { 0.0 }),
            scanlines,
            scan: None,
        }
    }

    /// Libera as texturas da GPU (ao fim do jogo).
    pub fn free(&mut self) {
        if let Some((t, _, _)) = self.tex.take() {
            crate::paint::free_texture(t);
        }
        if let Some((t, _)) = self.scan.take() {
            crate::paint::free_texture(t);
        }
    }

    /// Sobe o quadro para a textura. `false`: é igual ao que já está lá, e
    /// nada foi feito (muitos jogos andam a 20 ou 30 quadros por segundo e
    /// o core entrega o mesmo quadro duas ou três vezes).
    pub fn upload(&mut self, canvas: &mut WindowCanvas, frame: Frame) -> Result<bool> {
        if self.tex.is_some() && self.last.as_ref().is_some_and(|l| same_image(l, &frame)) {
            return Ok(false);
        }
        let (ow, oh) = (frame.width, frame.height);
        let stale = !matches!(&self.tex, Some((_, w, h)) if *w == ow && *h == oh);
        if stale {
            let mut t = canvas
                .create_texture_streaming(SdlFormat::RGBX32, ow, oh)
                .map_err(|e| anyhow!("textura {ow}x{oh}: {e}"))?;
            // Bilinear em todos os cores, igual aos apps.
            t.set_scale_mode(ScaleMode::Linear);
            if let Some((old, _, _)) = self.tex.replace((t, ow, oh)) {
                crate::paint::free_texture(old);
            }
        }
        let (t, _, _) = self.tex.as_mut().unwrap();
        self.last = None;
        t.with_lock(None, |buf, pitch| to_rgbx(&frame, buf, pitch)).map_err(|e| anyhow!("upload do quadro: {e}"))?;
        self.last = Some(frame);
        Ok(true)
    }

    /// O último quadro em `w`×`h`, limpo, sem curva nem scanlines: o
    /// screenshot e a miniatura de um estado.
    pub fn snapshot(&self, w: u32, h: u32) -> Option<image::RgbImage> {
        let f = self.last.as_ref()?;
        let mut rgbx = vec![0u8; f.width as usize * f.height as usize * 4];
        to_rgbx(f, &mut rgbx, f.width as usize * 4);
        let img = image::RgbaImage::from_raw(f.width, f.height, rgbx)?;
        let big = image::imageops::resize(&img, w, h, image::imageops::FilterType::Triangle);
        Some(image::DynamicImage::ImageRgba8(big).to_rgb8())
    }

    /// Desenha o último quadro na área `dst`, com o bilinear, reto ou curvo,
    /// e as scanlines por cima (se ligadas).
    pub fn draw(&mut self, canvas: &mut WindowCanvas, dst: (i32, i32, u32, u32)) {
        canvas.set_draw_color(Color::RGB(0, 0, 0));
        canvas.clear();
        let Some((tex, _, h)) = self.tex.as_ref() else {
            return;
        };
        let h = *h;
        if self.scanlines && !matches!(&self.scan, Some((_, sh)) if *sh == h) {
            let new = canvas.create_texture_static(SdlFormat::RGBA32, 1, h * 2).ok().and_then(|mut t| {
                t.update(None, &scanline_rows(h), 4).ok()?;
                t.set_blend_mode(BlendMode::Blend);
                t.set_scale_mode(ScaleMode::Linear);
                Some((t, h))
            });
            if let Some((old, _)) = std::mem::replace(&mut self.scan, new) {
                crate::paint::free_texture(old);
            }
        }
        let scan = if self.scanlines { self.scan.as_ref().map(|(t, _)| t) } else { None };
        self.curve.draw(canvas, tex, scan, dst);
    }
}

/// Malha curva em cache: (malha, vértices, faixa da borda, índices da
/// faixa).
type CurveMesh = (CrtMesh, Vec<Vertex>, Vec<Vertex>, Vec<i32>);

/// A curva (barril) do tubo do SixteeN: a textura desenhada numa malha
/// 32×32 com os cantos puxados para dentro, e uma faixa fina de preto que
/// suaviza a borda curva (o triângulo não tem anti-aliasing).
struct Curve {
    warp: f32,
    mesh: Option<CurveMesh>,
}

impl Curve {
    fn new(warp: f32) -> Self {
        Curve { warp, mesh: None }
    }

    /// `overlay`: as scanlines, desenhadas por cima na mesma geometria.
    fn draw(&mut self, canvas: &mut WindowCanvas, tex: &Texture, overlay: Option<&Texture>, dst: (i32, i32, u32, u32)) {
        if self.warp == 0.0 {
            let r = FRect::new(dst.0 as f32, dst.1 as f32, dst.2 as f32, dst.3 as f32);
            let _ = canvas.copy(tex, None, Some(r));
            if let Some(o) = overlay {
                let _ = canvas.copy(o, None, Some(r));
            }
            return;
        }
        let key = (dst.0, dst.1, dst.2, dst.3, self.warp.to_bits());
        if !matches!(&self.mesh, Some((m, ..)) if m.key == key) {
            let m = build_crt_mesh(dst, self.warp);
            let verts = m
                .verts
                .iter()
                .map(|v| Vertex {
                    position: FPoint::new(v.pos.0, v.pos.1),
                    color: FColor::RGBA(1.0, 1.0, 1.0, 1.0),
                    tex_coord: FPoint::new(v.uv.0, v.uv.1),
                })
                .collect();
            let (fv, fidx) = edge_feather(&m, EDGE_FEATHER_PX * dst.3 as f32 / 720.0);
            let feather = fv
                .iter()
                .map(|v| Vertex {
                    position: FPoint::new(v.pos.0, v.pos.1),
                    color: FColor::RGBA(0.0, 0.0, 0.0, v.alpha),
                    tex_coord: FPoint::new(0.0, 0.0),
                })
                .collect();
            self.mesh = Some((m, verts, feather, fidx));
        }
        let (m, verts, feather, fidx) = self.mesh.as_ref().unwrap();
        let _ = canvas.render_geometry(verts, Some(tex), &m.indices[..]);
        if let Some(o) = overlay {
            let _ = canvas.render_geometry(verts, Some(o), &m.indices[..]);
        }
        canvas.set_blend_mode(BlendMode::Blend);
        let _ = canvas.render_geometry(feather, None::<&Texture>, &fidx[..]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_three_is_centered_960_at_720p() {
        assert_eq!(game_rect(1280, 720, AspectMode::FourThree), (160, 0, 960, 720));
        assert_eq!(game_rect(1280, 720, AspectMode::Stretched), (0, 0, 1280, 720));
        assert_eq!(game_rect(1920, 1080, AspectMode::FourThree), (240, 0, 1440, 1080));
        // Com o console: encostado à esquerda, a barra toda à direita.
        assert_eq!(game_rect(1280, 720, AspectMode::FourThreeConsole), (0, 0, 960, 720));
    }

    #[test]
    fn scanlines_alternate_clear_and_dark() {
        let rows = scanline_rows(2);
        assert_eq!(rows.len(), 4 * 4);
        let alphas: Vec<u8> = rows.chunks(4).map(|p| p[3]).collect();
        assert_eq!(alphas, [0, SCANLINE_ALPHA, 0, SCANLINE_ALPHA]);
    }

    #[test]
    fn same_image_needs_equal_pixels_and_shape() {
        let f = |width, height, px: u8| Frame { width, height, pitch: width as usize * 2, format: PixelFormat::Rgb565, pixels: vec![px; 16] };
        assert!(same_image(&f(4, 2, 7), &f(4, 2, 7)));
        assert!(!same_image(&f(4, 2, 7), &f(4, 2, 8)));
        assert!(!same_image(&f(4, 2, 7), &f(2, 4, 7)));
    }

    #[test]
    fn frames_convert_to_rgbx() {
        let px = |frame: Frame| {
            let mut out = vec![0u8; frame.width as usize * 4];
            to_rgbx(&frame, &mut out, frame.width as usize * 4);
            out
        };
        // XRGB8888 (B, G, R, X na memória): vermelho e branco.
        let f = Frame { width: 2, height: 1, pitch: 8, format: PixelFormat::Xrgb8888, pixels: vec![0, 0, 255, 0, 255, 255, 255, 0] };
        assert_eq!(px(f), [255, 0, 0, 255, 255, 255, 255, 255]);
        // RGB565: vermelho cheio e verde cheio viram 255.
        let f = Frame { width: 2, height: 1, pitch: 4, format: PixelFormat::Rgb565, pixels: [0xF800u16, 0x07E0].iter().flat_map(|p| p.to_le_bytes()).collect() };
        assert_eq!(px(f), [255, 0, 0, 255, 0, 255, 0, 255]);
        // 0RGB1555: azul cheio.
        let f = Frame { width: 1, height: 1, pitch: 2, format: PixelFormat::Rgb1555, pixels: 0x001Fu16.to_le_bytes().to_vec() };
        assert_eq!(px(f), [0, 0, 255, 255]);
    }
}
