//! Desenho das telas do sistema numa tela lógica de 1280×720 que depois
//! passa pelo tubo, como o jogo. As telas montam uma lista de comandos
//! (`Painter`): textos e imagens viram texturas antes, porque dentro do
//! alvo de renderização o canvas não cria textura nova. Depois `render`
//! executa a lista no alvo.

use std::collections::HashMap;
use std::path::Path;

use anyhow::{anyhow, Result};
use sdl3::pixels::{Color, FColor, PixelFormat as SdlFormat};
use sdl3::rect::Rect;
use sdl3::render::{BlendMode, FPoint, FRect, ScaleMode, Texture, Vertex, WindowCanvas};
use retroplay_domain::fit_without_upscale;

/// A tela lógica do sistema.
pub const W: f32 = 1280.0;
pub const H: f32 = 720.0;

/// A fonte do RetroPlay_OS (Varela Round, OFL), embutida no binário.
const FONT: &[u8] = include_bytes!("../assets/fonts/VarelaRound-Regular.ttf");

/// Paleta do SNES americano.
pub mod pal {
    use sdl3::pixels::Color;
    pub const LIGHT: Color = Color::RGB(0xD9, 0xD7, 0xDF);
    pub const GREY: Color = Color::RGB(0xB0, 0xAE, 0xB8);
    pub const DARK: Color = Color::RGB(0x6F, 0x6D, 0x79);
    pub const INK: Color = Color::RGB(0x2B, 0x29, 0x33);
    pub const LAV: Color = Color::RGB(0xB6, 0xA9, 0xEE);
    pub const PURPLE: Color = Color::RGB(0x56, 0x44, 0xB8);
    pub const BG_TOP: Color = Color::RGB(0x3B, 0x39, 0x46);
    pub const BG_BOTTOM: Color = Color::RGB(0x17, 0x16, 0x1D);
    pub const SLOT: Color = Color::RGB(0x0C, 0x0B, 0x10);
    pub const WHITE: Color = Color::RGB(0xFF, 0xFF, 0xFF);
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

enum Cmd {
    Fill(FRect, Color),
    Grad(FRect, Color, Color),
    Tex { key: String, dst: FRect, tint: Color, angle: f64 },
    Clip(Option<Rect>),
}

/// Texturas prontas (textos, imagens, o disco base), por chave.
pub struct Assets {
    font: fontdue::Font,
    map: HashMap<String, (Texture, u32, u32)>,
    /// Imagens que falharam: não tentar de novo a cada quadro.
    missing: std::collections::HashSet<String>,
}

impl Assets {
    pub fn new() -> Result<Self> {
        let font = fontdue::Font::from_bytes(FONT, fontdue::FontSettings::default())
            .map_err(|e| anyhow!("fonte: {e}"))?;
        Ok(Assets { font, map: HashMap::new(), missing: Default::default() })
    }

    fn upload(canvas: &mut WindowCanvas, rgba: &[u8], w: u32, h: u32) -> Option<Texture> {
        let mut t = canvas.create_texture_static(SdlFormat::RGBA32, w.max(1), h.max(1)).ok()?;
        t.update(None, rgba, w as usize * 4).ok()?;
        t.set_blend_mode(BlendMode::Blend);
        t.set_scale_mode(ScaleMode::Linear);
        Some(t)
    }

    /// Largura de um texto em pixels.
    pub fn measure(&self, s: &str, px: f32) -> f32 {
        let mut x = 0.0;
        let mut prev = None;
        for c in s.chars() {
            if let Some(p) = prev {
                x += self.font.horizontal_kern(p, c, px).unwrap_or(0.0);
            }
            x += self.font.metrics(c, px).advance_width;
            prev = Some(c);
        }
        x
    }

    /// Texto branco (tingido na hora de desenhar) como textura.
    fn text(&mut self, canvas: &mut WindowCanvas, s: &str, px: f32) -> Option<(String, u32, u32)> {
        let key = format!("t:{px}:{s}");
        if let Some((_, w, h)) = self.map.get(&key) {
            return Some((key, *w, *h));
        }
        let lm = self.font.horizontal_line_metrics(px)?;
        let w = self.measure(s, px).ceil() as u32 + 4;
        let h = (lm.ascent - lm.descent).ceil() as u32 + 2;
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        let mut x = 1.0f32;
        let mut prev = None;
        for c in s.chars() {
            if let Some(p) = prev {
                x += self.font.horizontal_kern(p, c, px).unwrap_or(0.0);
            }
            let (m, bmp) = self.font.rasterize(c, px);
            let gx = (x + m.xmin as f32).round() as i32;
            let gy = (lm.ascent - m.height as f32 - m.ymin as f32).round() as i32 + 1;
            for row in 0..m.height {
                for col in 0..m.width {
                    let (px_x, px_y) = (gx + col as i32, gy + row as i32);
                    if px_x < 0 || px_y < 0 || px_x >= w as i32 || px_y >= h as i32 {
                        continue;
                    }
                    let a = bmp[row * m.width + col];
                    let o = ((px_y as u32 * w + px_x as u32) * 4) as usize;
                    rgba[o] = 255;
                    rgba[o + 1] = 255;
                    rgba[o + 2] = 255;
                    rgba[o + 3] = rgba[o + 3].max(a);
                }
            }
            x += m.advance_width;
            prev = Some(c);
        }
        let t = Self::upload(canvas, &rgba, w, h)?;
        self.map.insert(key.clone(), (t, w, h));
        Some((key, w, h))
    }

    /// Texto desenhado direto na tela (fora do alvo das telas), para o
    /// FPS/temperatura por cima do jogo. Com fundo escuro opcional.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_direct(&mut self, canvas: &mut WindowCanvas, s: &str, px: f32, x: f32, y: f32, c: Color, backdrop: bool) {
        // O texto muda a cada segundo: não deixa o cache crescer sem fim.
        if self.map.len() > 128 {
            self.map.retain(|k, _| !k.starts_with("t:"));
        }
        let Some((key, w, h)) = self.text(canvas, s, px) else {
            return;
        };
        if backdrop {
            canvas.set_blend_mode(BlendMode::Blend);
            canvas.set_draw_color(Color::RGBA(0, 0, 0, 150));
            let _ = canvas.fill_rect(FRect::new(x - 6.0, y - 2.0, w as f32 + 12.0, h as f32 + 4.0));
        }
        if let Some((t, _, _)) = self.map.get_mut(&key) {
            t.set_color_mod(c.r, c.g, c.b);
            t.set_alpha_mod(c.a);
            let _ = canvas.copy(t, None, FRect::new(x, y, w as f32, h as f32));
        }
    }

    /// Imagem do disco, reduzida (nunca ampliada) para caber em `max`.
    fn image(&mut self, canvas: &mut WindowCanvas, path: &Path, max: (u32, u32)) -> Option<(String, u32, u32)> {
        let key = format!("i:{}x{}:{}", max.0, max.1, path.display());
        if let Some((_, w, h)) = self.map.get(&key) {
            return Some((key, *w, *h));
        }
        if self.missing.contains(&key) {
            return None;
        }
        let loaded = image::open(path).ok().map(|img| {
            let (w, h) = fit_without_upscale((img.width(), img.height()), max);
            let img = if (w, h) == (img.width(), img.height()) {
                img
            } else {
                img.resize_exact(w, h, image::imageops::FilterType::Lanczos3)
            };
            img.to_rgba8()
        });
        let Some(rgba) = loaded else {
            self.missing.insert(key);
            return None;
        };
        let (w, h) = rgba.dimensions();
        let t = Self::upload(canvas, rgba.as_raw(), w, h)?;
        self.map.insert(key.clone(), (t, w, h));
        Some((key, w, h))
    }

    /// Um disco branco liso (bolinhas do logo, o encaixe do CD), tingido ao
    /// desenhar.
    fn disc(&mut self, canvas: &mut WindowCanvas) -> Option<String> {
        const N: u32 = 128;
        let key = "disc".to_string();
        if self.map.contains_key(&key) {
            return Some(key);
        }
        let mut rgba = vec![0u8; (N * N * 4) as usize];
        let c = N as f32 / 2.0;
        for y in 0..N {
            for x in 0..N {
                let d = ((x as f32 + 0.5 - c).powi(2) + (y as f32 + 0.5 - c).powi(2)).sqrt();
                let a = ((c - d).clamp(0.0, 1.0) * 255.0) as u8;
                let o = ((y * N + x) * 4) as usize;
                rgba[o..o + 4].copy_from_slice(&[255, 255, 255, a]);
            }
        }
        let t = Self::upload(canvas, &rgba, N, N)?;
        self.map.insert(key.clone(), (t, N, N));
        Some(key)
    }
}

/// Monta os comandos de uma tela.
pub struct Painter<'a> {
    canvas: &'a mut WindowCanvas,
    pub assets: &'a mut Assets,
    cmds: Vec<Cmd>,
}

impl<'a> Painter<'a> {
    pub fn new(canvas: &'a mut WindowCanvas, assets: &'a mut Assets) -> Self {
        Painter { canvas, assets, cmds: Vec::new() }
    }

    pub fn fill(&mut self, x: f32, y: f32, w: f32, h: f32, c: Color) {
        self.cmds.push(Cmd::Fill(FRect::new(x, y, w, h), c));
    }

    /// Retângulo com borda (`b` px) na cor `border`.
    #[allow(clippy::too_many_arguments)]
    pub fn frame(&mut self, x: f32, y: f32, w: f32, h: f32, b: f32, border: Color, inside: Color) {
        self.fill(x, y, w, h, border);
        self.fill(x + b, y + b, w - 2.0 * b, h - 2.0 * b, inside);
    }

    pub fn grad(&mut self, x: f32, y: f32, w: f32, h: f32, top: Color, bottom: Color) {
        self.cmds.push(Cmd::Grad(FRect::new(x, y, w, h), top, bottom));
    }

    pub fn clip(&mut self, r: Option<(f32, f32, f32, f32)>) {
        self.cmds.push(Cmd::Clip(r.map(|(x, y, w, h)| Rect::new(x as i32, y as i32, w as u32, h as u32))));
    }

    /// Texto com o topo em `y`. Devolve a largura.
    pub fn text(&mut self, s: &str, px: f32, x: f32, y: f32, c: Color, align: Align) -> f32 {
        let Some((key, w, h)) = self.assets.text(self.canvas, s, px) else {
            return 0.0;
        };
        let x = match align {
            Align::Left => x,
            Align::Center => x - w as f32 / 2.0,
            Align::Right => x - w as f32,
        };
        self.cmds.push(Cmd::Tex { key, dst: FRect::new(x, y, w as f32, h as f32), tint: c, angle: 0.0 });
        w as f32
    }

    /// Imagem centrada no retângulo, no tamanho dela (nunca ampliada).
    /// Devolve o retângulo ocupado, ou `None` se a imagem não existe.
    pub fn image(&mut self, path: &Path, x: f32, y: f32, w: f32, h: f32, angle: f64) -> Option<(f32, f32, f32, f32)> {
        let (key, iw, ih) = self.assets.image(self.canvas, path, (w as u32, h as u32))?;
        let (dx, dy) = (x + (w - iw as f32) / 2.0, y + (h - ih as f32) / 2.0);
        self.cmds.push(Cmd::Tex {
            key,
            dst: FRect::new(dx, dy, iw as f32, ih as f32),
            tint: pal::WHITE,
            angle,
        });
        Some((dx, dy, iw as f32, ih as f32))
    }

    /// Imagem carregada num tamanho fixo (`max`) e desenhada com escala e
    /// rotação em volta de (cx, cy). Para animações: o cache não cria uma
    /// textura por tamanho.
    #[allow(clippy::too_many_arguments)]
    pub fn image_scaled(&mut self, path: &Path, max: (u32, u32), cx: f32, cy: f32, scale: f32, angle: f64) -> bool {
        let Some((key, iw, ih)) = self.assets.image(self.canvas, path, max) else {
            return false;
        };
        let (w, h) = (iw as f32 * scale, ih as f32 * scale);
        self.cmds.push(Cmd::Tex { key, dst: FRect::new(cx - w / 2.0, cy - h / 2.0, w, h), tint: pal::WHITE, angle });
        true
    }

    /// Imagem esticada para preencher o retângulo (etiqueta do cartucho).
    pub fn image_fill(&mut self, path: &Path, x: f32, y: f32, w: f32, h: f32) -> bool {
        let Some((key, _, _)) = self.assets.image(self.canvas, path, (w as u32 * 2, h as u32 * 2)) else {
            return false;
        };
        self.cmds.push(Cmd::Tex { key, dst: FRect::new(x, y, w, h), tint: pal::WHITE, angle: 0.0 });
        true
    }

    /// Círculo cheio de raio `r` centrado em (cx, cy).
    pub fn circle(&mut self, cx: f32, cy: f32, r: f32, c: Color) {
        if let Some(key) = self.assets.disc(self.canvas) {
            self.cmds.push(Cmd::Tex { key, dst: FRect::new(cx - r, cy - r, 2.0 * r, 2.0 * r), tint: c, angle: 0.0 });
        }
    }

    /// Executa os comandos no alvo `target` (1280×720).
    pub fn render(self, target: &mut Texture) -> Result<()> {
        let Painter { canvas, assets, cmds } = self;
        let mut err = None;
        canvas
            .with_texture_canvas(target, |c| {
                c.set_blend_mode(BlendMode::Blend);
                c.set_draw_color(Color::RGB(0, 0, 0));
                c.clear();
                for cmd in &cmds {
                    match cmd {
                        Cmd::Fill(r, col) => {
                            c.set_draw_color(*col);
                            let _ = c.fill_rect(*r);
                        }
                        Cmd::Grad(r, top, bottom) => {
                            let f = |k: &Color| FColor::RGBA(k.r as f32 / 255.0, k.g as f32 / 255.0, k.b as f32 / 255.0, 1.0);
                            let z = FPoint::new(0.0, 0.0);
                            let v = |x: f32, y: f32, k: &Color| Vertex { position: FPoint::new(x, y), color: f(k), tex_coord: z };
                            let verts = [
                                v(r.x, r.y, top),
                                v(r.x + r.w, r.y, top),
                                v(r.x + r.w, r.y + r.h, bottom),
                                v(r.x, r.y + r.h, bottom),
                            ];
                            let _ = c.render_geometry(&verts, None::<&Texture>, &[0i32, 1, 2, 0, 2, 3][..]);
                        }
                        Cmd::Tex { key, dst, tint, angle } => {
                            if let Some((t, _, _)) = assets.map.get_mut(key) {
                                t.set_color_mod(tint.r, tint.g, tint.b);
                                t.set_alpha_mod(tint.a);
                                let r = if *angle == 0.0 {
                                    c.copy(t, None, *dst)
                                } else {
                                    c.copy_ex(t, None, *dst, *angle, None, false, false)
                                };
                                if let Err(e) = r {
                                    err = Some(e.to_string());
                                }
                            }
                        }
                        Cmd::Clip(r) => c.set_clip_rect(*r),
                    }
                }
                c.set_clip_rect(None);
            })
            .map_err(|e| anyhow!("alvo da tela: {e}"))?;
        if let Some(e) = err {
            log::warn!("desenho: {e}");
        }
        Ok(())
    }
}

/// O alvo de 1280×720 onde as telas são desenhadas.
pub fn ui_target(canvas: &mut WindowCanvas) -> Result<Texture> {
    let mut t = canvas
        .create_texture_target(SdlFormat::RGBA32, W as u32, H as u32)
        .map_err(|e| anyhow!("alvo da tela: {e}"))?;
    t.set_scale_mode(ScaleMode::Linear);
    Ok(t)
}
