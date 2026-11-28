//! Capturas de tela para teste (sem janela visível).

use std::path::Path;

use anyhow::{anyhow, Result};
use sdl3::render::WindowCanvas;

pub fn save(canvas: &WindowCanvas, path: &Path) -> Result<()> {
    let s = canvas
        .read_pixels(None::<sdl3::rect::Rect>)
        .map_err(|e| anyhow!("lendo a tela: {e}"))?;
    s.save_bmp(path).map_err(|e| anyhow!("salvando {}: {e}", path.display()))?;
    log::info!("tela salva em {}", path.display());
    Ok(())
}
