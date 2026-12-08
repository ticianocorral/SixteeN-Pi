//! A imagem do jogo na tela: quadro do core → RGB565 → textura com bilinear
//! em duas passadas (2× numa textura intermediária e depois para a tela) →
//! reta, ou na malha com a curva (barril) do tubo do SixteeN (opção). Só
//! isso: sem filtro RF (saiu na 1.9.0: o blargg custava ~7 ms por quadro na
//! CPU), scanlines, vinheta nem brilho do vidro. As telas do sistema vão
//! retas, sem efeito.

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

/// Converte um quadro do core para RGB565. RGB565 já passa direto.
fn to_rgb565<'a>(frame: &'a Frame, buf: &'a mut Vec<u16>) -> (&'a [u8], usize) {
    let (w, h) = (frame.width as usize, frame.height as usize);
    let pitch = if frame.pitch == 0 {
        w * frame.format.bytes_per_pixel()
    } else {
        frame.pitch
    };
    match frame.format {
        PixelFormat::Rgb565 => (&frame.pixels[..], pitch),
        PixelFormat::Rgb1555 => {
            buf.resize(w * h, 0);
            for y in 0..h {
                let row = &frame.pixels[y * pitch..];
                for x in 0..w {
                    let p = u16::from_le_bytes([row[x * 2], row[x * 2 + 1]]);
                    let (r, g, b) = ((p >> 10) & 0x1F, (p >> 5) & 0x1F, p & 0x1F);
                    buf[y * w + x] = (r << 11) | (((g << 1) | (g >> 4)) << 5) | b;
                }
            }
            (as_bytes(buf), w * 2)
        }
        PixelFormat::Xrgb8888 => {
            buf.resize(w * h, 0);
            for y in 0..h {
                let row = &frame.pixels[y * pitch..];
                for x in 0..w {
                    let o = x * 4; // B, G, R, X
                    let (b, g, r) = (row[o] as u16, row[o + 1] as u16, row[o + 2] as u16);
                    buf[y * w + x] = ((r >> 3) << 11) | ((g >> 2) << 5) | (b >> 3);
                }
            }
            (as_bytes(buf), w * 2)
        }
    }
}

/// O quadro RGB565 é todo (quase) preto? Olha um pixel a cada 8 em cada 8
/// linhas: barato, e basta para ver o fade da BIOS começando.
fn is_dark(bytes: &[u8], w: usize, h: usize, pitch: usize) -> bool {
    for y in (0..h).step_by(8) {
        for x in (0..w).step_by(8) {
            let o = y * pitch + x * 2;
            let Some(px) = bytes.get(o..o + 2) else { return true };
            let p = u16::from_le_bytes([px[0], px[1]]);
            let (r, g, b) = ((p >> 11) & 0x1F, (p >> 5) & 0x3F, p & 0x1F);
            if r > 3 || g > 6 || b > 3 {
                return false;
            }
        }
    }
    true
}

fn as_bytes(v: &[u16]) -> &[u8] {
    // SAFETY: ver um &[u16] como &[u8] com o dobro do tamanho é sempre
    // válido (u8 não tem alinhamento nem valores inválidos).
    unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u8, v.len() * 2) }
}

pub struct Video {
    conv: Vec<u16>,
    tex: Option<(Texture, u32, u32)>,
    curve: Curve,
    /// A textura intermediária 2× da primeira passada de bilinear, e o
    /// tamanho do quadro para o qual foi criada.
    smooth: Option<(Texture, u32, u32)>,
    /// O último quadro era todo (quase) preto: o core ainda carregando.
    pub dark: bool,
}

impl Video {
    /// `curve`: a opção "Curva da tela"; desligada, a imagem vai reta.
    pub fn new(signal: Signal, curve: bool) -> Self {
        // O quadro chega cru (256 a 320 px) e, ampliado 3 a 4× com uma
        // passada só de bilinear, os pixels aparecem: duas passadas suavizam
        // (o filtro fica um "tent" de tent, quase um B-spline), a custo
        // quase zero na GPU.
        Video {
            conv: Vec::new(),
            tex: None,
            curve: Curve::new(if curve { signal.warp() } else { 0.0 }),
            smooth: None,
            dark: true,
        }
    }

    /// Libera as texturas da GPU (ao fim do jogo).
    pub fn free(&mut self) {
        if let Some((t, _, _)) = self.tex.take() {
            crate::paint::free_texture(t);
        }
        if let Some((t, _, _)) = self.smooth.take() {
            crate::paint::free_texture(t);
        }
    }

    /// Sobe o quadro para a textura.
    pub fn upload(&mut self, canvas: &mut WindowCanvas, frame: &Frame) -> Result<()> {
        let (src, pitch) = to_rgb565(frame, &mut self.conv);
        self.dark = is_dark(src, frame.width as usize, frame.height as usize, pitch);
        let (out, ow, oh, opitch) = (src, frame.width, frame.height, pitch);
        let stale = !matches!(&self.tex, Some((_, w, h)) if *w == ow && *h == oh);
        if stale {
            let mut t = canvas
                .create_texture_streaming(SdlFormat::RGB565, ow, oh)
                .map_err(|e| anyhow!("textura {ow}x{oh}: {e}"))?;
            // Bilinear em todos os cores, igual aos apps.
            t.set_scale_mode(ScaleMode::Linear);
            if let Some((old, _, _)) = self.tex.replace((t, ow, oh)) {
                crate::paint::free_texture(old);
            }
        }
        let (t, _, _) = self.tex.as_mut().unwrap();
        t.update(None, &out[..opitch * oh as usize], opitch)
            .map_err(|e| anyhow!("upload do quadro: {e}"))?;
        Ok(())
    }

    /// Desenha o último quadro na área `dst`, com o bilinear, reto ou curvo.
    pub fn draw(&mut self, canvas: &mut WindowCanvas, dst: (i32, i32, u32, u32)) {
        canvas.set_draw_color(Color::RGB(0, 0, 0));
        canvas.clear();
        let Some((tex, w, h)) = self.tex.as_ref() else {
            return;
        };
        let mid = &mut self.smooth;
        let (mw, mh) = (w * 2, h * 2);
        if !matches!(mid, Some((_, a, b)) if *a == mw && *b == mh) {
            let new = canvas.create_texture_target(SdlFormat::RGBA32, mw, mh).ok().map(|mut t| {
                t.set_scale_mode(ScaleMode::Linear);
                (t, mw, mh)
            });
            if let Some((old, _, _)) = std::mem::replace(mid, new) {
                crate::paint::free_texture(old);
            }
        }
        let Some((mt, _, _)) = mid.as_mut() else {
            self.curve.draw(canvas, tex, dst);
            return;
        };
        let ok = canvas
            .with_texture_canvas(mt, |c| {
                let _ = c.copy(tex, None, None);
            })
            .is_ok();
        if ok {
            self.curve.draw(canvas, mt, dst);
        } else {
            self.curve.draw(canvas, tex, dst);
        }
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

    fn draw(&mut self, canvas: &mut WindowCanvas, tex: &Texture, dst: (i32, i32, u32, u32)) {
        if self.warp == 0.0 {
            let r = FRect::new(dst.0 as f32, dst.1 as f32, dst.2 as f32, dst.3 as f32);
            let _ = canvas.copy(tex, None, Some(r));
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
    fn dark_frame_detection() {
        let black = vec![0u8; 16 * 16 * 2];
        assert!(is_dark(&black, 16, 16, 32));
        let mut lit = black.clone();
        lit[0] = 0xFF;
        lit[1] = 0xFF;
        assert!(!is_dark(&lit, 16, 16, 32));
    }

    #[test]
    fn xrgb_converts_to_565() {
        let frame = Frame {
            width: 2,
            height: 1,
            pitch: 8,
            format: PixelFormat::Xrgb8888,
            pixels: vec![0, 0, 255, 0, 255, 255, 255, 0], // vermelho, branco
        };
        let mut buf = Vec::new();
        let (bytes, pitch) = to_rgb565(&frame, &mut buf);
        assert_eq!(pitch, 4);
        assert_eq!(u16::from_le_bytes([bytes[0], bytes[1]]), 0xF800);
        assert_eq!(u16::from_le_bytes([bytes[2], bytes[3]]), 0xFFFF);
    }
}
