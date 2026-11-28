//! A imagem do jogo na tela: quadro do core → RGB565 → filtro blargg (sinal
//! do console) → textura com bilinear → malha curva do tubo do SixteeN
//! (cantos arredondados, vinheta) → brilho do vidro por cima.

use anyhow::{anyhow, Result};
use sdl3::pixels::{Color, FColor, PixelFormat as SdlFormat};
use sdl3::render::{BlendMode, FPoint, ScaleMode, Texture, Vertex, WindowCanvas};
use retroplay_domain::crt::{
    build_crt_mesh, edge_feather, glass_sheen_alpha, scanline_shade, scanline_strength, CrtMesh, EDGE_FEATHER_PX,
    SCAN_SUB, SHEEN_GRID,
};
use retroplay_domain::{AspectMode, Signal};
use retroplay_emulation::{Frame, PixelFormat};
use retroplay_ntsc::{NtscFilter, Preset};

/// O sinal da época vira o preset do blargg, como o `look_preset` do SixteeN.
pub fn preset_for(signal: Signal) -> Preset {
    match signal {
        Signal::Rf => Preset::Rf,
        Signal::Composite => Preset::Composite,
    }
}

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

/// Converte um quadro do core para RGB565 (o que o blargg come). RGB565 já
/// passa direto.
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

fn as_bytes(v: &[u16]) -> &[u8] {
    // SAFETY: ver um &[u16] como &[u8] com o dobro do tamanho é sempre
    // válido (u8 não tem alinhamento nem valores inválidos).
    unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u8, v.len() * 2) }
}

pub struct Video {
    ntsc: NtscFilter,
    conv: Vec<u16>,
    tex: Option<(Texture, u32, u32)>,
    tube: Tube,
}

impl Video {
    /// `curve`: a opção "Curva da tela"; desligada, o tubo fica reto.
    /// `scanlines`: a força das scanlines (0 = desligadas).
    pub fn new(signal: Signal, curve: bool, scanlines: f32) -> Self {
        let mut tube = Tube::new(if curve { signal.warp() } else { 0.0 });
        tube.set_scanlines(scanlines, 224);
        Video { ntsc: NtscFilter::new(preset_for(signal)), conv: Vec::new(), tex: None, tube }
    }

    /// Passa o quadro pelo filtro e sobe para a textura.
    pub fn upload(&mut self, canvas: &mut WindowCanvas, frame: &Frame) -> Result<()> {
        let (src, pitch) = to_rgb565(frame, &mut self.conv);
        let (out, ow, oh) = self.ntsc.process(src, frame.width, frame.height, pitch);
        let stale = !matches!(&self.tex, Some((_, w, h)) if *w == ow && *h == oh);
        if stale {
            let mut t = canvas
                .create_texture_streaming(SdlFormat::RGB565, ow, oh)
                .map_err(|e| anyhow!("textura {ow}x{oh}: {e}"))?;
            // Bilinear em todos os cores, igual aos apps.
            t.set_scale_mode(ScaleMode::Linear);
            self.tex = Some((t, ow, oh));
        }
        // Uma scanline por linha do jogo (224 no SNES, 240 no PSX...).
        let base = self.tube.scan_base;
        self.tube.set_scanlines(base, oh);
        let (t, _, _) = self.tex.as_mut().unwrap();
        t.update(None, as_bytes(out), ow as usize * 2)
            .map_err(|e| anyhow!("upload do quadro: {e}"))?;
        Ok(())
    }

    /// Desenha o último quadro na área `dst` com o tubo.
    pub fn draw(&mut self, canvas: &mut WindowCanvas, dst: (i32, i32, u32, u32)) {
        canvas.set_draw_color(Color::RGB(0, 0, 0));
        canvas.clear();
        if let Some((tex, _, _)) = self.tex.as_ref() {
            self.tube.draw(canvas, tex, dst);
        }
    }
}

/// Malha do tubo em cache: (malha, vértices, faixa da borda, índices da
/// faixa, a malha em branco para as scanlines).
type TubeMesh = (CrtMesh, Vec<Vertex>, Vec<Vertex>, Vec<i32>, Vec<Vertex>);

/// Malha do brilho do vidro em cache: (retângulo, vértices, índices).
type SheenMesh = ((i32, i32, u32, u32), Vec<Vertex>, Vec<i32>);

/// O tubo do SixteeN: qualquer textura (quadro do jogo ou a tela do menu)
/// desenhada na malha curva com vinheta, e o brilho do vidro por cima.
pub struct Tube {
    warp: f32,
    /// Força das scanlines (0 = desligadas) e linhas da imagem.
    scan_base: f32,
    scan_lines: u32,
    /// Textura das scanlines: (linhas, força em %) → textura 2×(linhas·8).
    scan: Option<((u32, u32), Texture)>,
    /// Malha curva, seus vértices no SDL e a faixa que suaviza a borda.
    mesh: Option<TubeMesh>,
    sheen: Option<SheenMesh>,
}

impl Tube {
    pub fn new(warp: f32) -> Self {
        Tube { warp, scan_base: 0.0, scan_lines: 240, scan: None, mesh: None, sheen: None }
    }

    /// Scanlines suaves por cima da imagem: `base` é a força (0 desliga),
    /// `lines` as linhas da imagem de origem (uma scanline por linha).
    pub fn set_scanlines(&mut self, base: f32, lines: u32) {
        self.scan_base = base;
        self.scan_lines = lines.max(1);
    }

    pub fn draw(&mut self, canvas: &mut WindowCanvas, tex: &Texture, dst: (i32, i32, u32, u32)) {
        let key = (dst.0, dst.1, dst.2, dst.3, self.warp.to_bits());
        if !matches!(&self.mesh, Some((m, ..)) if m.key == key) {
            let m0 = build_crt_mesh(dst, self.warp);
            let white: Vec<Vertex> = m0
                .verts
                .iter()
                .map(|v| Vertex {
                    position: FPoint::new(v.pos.0, v.pos.1),
                    color: FColor::RGBA(1.0, 1.0, 1.0, 1.0),
                    tex_coord: FPoint::new(v.uv.0, v.uv.1),
                })
                .collect();
            let m = m0;
            let verts = m
                .verts
                .iter()
                .map(|v| Vertex {
                    position: FPoint::new(v.pos.0, v.pos.1),
                    color: FColor::RGBA(v.shade, v.shade, v.shade, 1.0),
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
            self.mesh = Some((m, verts, feather, fidx, white));
        }
        let (m, verts, _, _, _) = self.mesh.as_ref().unwrap();
        let _ = canvas.render_geometry(verts, Some(tex), &m.indices[..]);
        self.draw_scanlines(canvas, dst);
        self.draw_sheen(canvas, dst);
        // Por último, a borda suavizada (por cima do aro do vidro também).
        let (_, _, feather, fidx, _) = self.mesh.as_ref().unwrap();
        canvas.set_blend_mode(BlendMode::Blend);
        let _ = canvas.render_geometry(feather, None::<&Texture>, &fidx[..]);
    }

    /// Scanlines como no SixteeN: uma textura de 2 px de largura com o
    /// degradê de cada linha, multiplicada por cima da imagem na mesma malha
    /// curva. Uma passada a mais com uma textura minúscula: quase de graça.
    fn draw_scanlines(&mut self, canvas: &mut WindowCanvas, dst: (i32, i32, u32, u32)) {
        let s = scanline_strength(self.scan_base, dst.3 as f32 / self.scan_lines as f32);
        if s <= 0.0 {
            return;
        }
        let key = (self.scan_lines, (s * 100.0).round() as u32);
        if !matches!(&self.scan, Some((k, _)) if *k == key) {
            let h = self.scan_lines * SCAN_SUB;
            let mut data = Vec::with_capacity((2 * h * 4) as usize);
            for y in 0..h {
                let g = (scanline_shade(y % SCAN_SUB, s).clamp(0.0, 1.0) * 255.0).round() as u8;
                for _ in 0..2 {
                    data.extend_from_slice(&[g, g, g, 255]);
                }
            }
            self.scan = canvas.create_texture_streaming(SdlFormat::RGBA32, 2, h).ok().and_then(|mut t| {
                t.set_blend_mode(BlendMode::Mul);
                t.set_scale_mode(ScaleMode::Linear);
                t.update(None, &data, 8).ok()?;
                Some((key, t))
            });
        }
        if let (Some((_, tex)), Some((m, _, _, _, white))) = (&self.scan, &self.mesh) {
            let _ = canvas.render_geometry(white, Some(tex), &m.indices[..]);
        }
    }

    /// O brilho do vidro sobre a mesma curva, como `draw_glass_sheen` do
    /// SixteeN.
    fn draw_sheen(&mut self, canvas: &mut WindowCanvas, dst: (i32, i32, u32, u32)) {
        if !matches!(&self.sheen, Some((k, _, _)) if *k == dst) {
            let n = SHEEN_GRID;
            let (sx, sy, sw, sh) = (dst.0 as f32, dst.1 as f32, dst.2 as f32, dst.3 as f32);
            let mut verts = Vec::with_capacity((n + 1) * (n + 1));
            for j in 0..=n {
                for i in 0..=n {
                    let (u, v) = (i as f32 / n as f32, j as f32 / n as f32);
                    let (dx, dy) = retroplay_domain::crt::barrel(u * 2.0 - 1.0, v * 2.0 - 1.0, self.warp);
                    verts.push(Vertex {
                        position: FPoint::new(sx + (dx * 0.5 + 0.5) * sw, sy + (dy * 0.5 + 0.5) * sh),
                        color: FColor::RGBA(0.96, 0.98, 1.0, glass_sheen_alpha(u, v)),
                        tex_coord: FPoint::new(0.0, 0.0),
                    });
                }
            }
            let stride = (n + 1) as i32;
            let mut idx = Vec::with_capacity(n * n * 6);
            for j in 0..n as i32 {
                for i in 0..n as i32 {
                    let a = j * stride + i;
                    idx.extend_from_slice(&[a, a + stride, a + 1, a + 1, a + stride, a + stride + 1]);
                }
            }
            self.sheen = Some((dst, verts, idx));
        }
        let (_, verts, idx) = self.sheen.as_ref().unwrap();
        canvas.set_blend_mode(BlendMode::Blend);
        let _ = canvas.render_geometry(verts, None::<&Texture>, &idx[..]);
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
