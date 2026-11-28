//! Um jogo rodando na tela, só o jogo. Core libretro no processo, sinal
//! blargg da época, bilinear, tubo do SixteeN, controles plug and play.
//! Progresso só como no console original: bateria do cartucho ou memory
//! card do PSX, gravados assim que mudam. Sem save state.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, Context, Result};
use sdl3::audio::{AudioFormat, AudioSpec, AudioStreamOwner};
use retroplay_domain::saves::SAVE_CHECK_FRAMES;
use retroplay_domain::{is_exit_combo, save_path, Config, Console};
use retroplay_emulation::{Core, MAX_PORTS};

use crate::pad::{BUTTON_BITS, MAX_PADS};
use crate::paint::{pal, Assets};
use crate::session::Session;
use crate::video::{game_rect, Video};

/// Um jogo para ligar.
pub struct GameArgs {
    pub core: PathBuf,
    pub rom: PathBuf,
    pub console: Console,
    pub system_dir: PathBuf,
    pub save_dir: PathBuf,
    /// Captura de teste: roda `frames` quadros, salva a tela e sai.
    pub shot: Option<(PathBuf, u32)>,
}

/// Como o jogo terminou.
#[derive(Debug, PartialEq, Eq)]
pub enum GameEnd {
    /// L+R+START+SELECT: volta para a lista.
    Back,
    /// Fechar a janela / desligar.
    Quit,
}

/// Lê a ROM. Um `.zip` entrega o primeiro arquivo com extensão do console.
fn read_rom(rom: &Path, console: Console) -> Result<(PathBuf, Vec<u8>)> {
    let is_zip = rom
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("zip"));
    if !is_zip {
        let data = std::fs::read(rom).with_context(|| format!("lendo {}", rom.display()))?;
        return Ok((rom.to_path_buf(), data));
    }
    let file = std::fs::File::open(rom).with_context(|| format!("abrindo {}", rom.display()))?;
    let mut zip = zip::ZipArchive::new(file).context("zip inválido")?;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i)?;
        let name = entry.name()?.to_string();
        let ext = Path::new(&name).extension().and_then(|e| e.to_str()).unwrap_or("");
        if ext != "zip" && console.accepts(ext) {
            let mut data = Vec::with_capacity(entry.size() as usize);
            entry.read_to_end(&mut data)?;
            // O core vê o nome de dentro do zip (alguns olham a extensão).
            return Ok((rom.with_file_name(name), data));
        }
    }
    bail!("nenhuma ROM de {} dentro de {}", console.label(), rom.display())
}

/// Grava a bateria/memory card se mudou desde a última gravação. Escreve
/// num arquivo temporário e renomeia: faltar energia no meio nunca deixa
/// um save pela metade.
fn flush_save(core: &mut Core, path: &Path, saved: &mut Option<Vec<u8>>) {
    let Some(bytes) = core.sram().filter(|b| !b.is_empty()) else {
        return;
    };
    if saved.as_deref() == Some(&bytes[..]) {
        return;
    }
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let tmp = path.with_extension("tmp");
    let ok = std::fs::write(&tmp, &bytes).and_then(|_| std::fs::rename(&tmp, path));
    match ok {
        Ok(()) => {
            log::info!("save gravado em {}", path.display());
            *saved = Some(bytes);
        }
        Err(e) => log::warn!("não deu para gravar {}: {e}", path.display()),
    }
}

/// Temperatura do processador em °C (no Pi, `thermal_zone0`). Fora do
/// Linux, ou sem o arquivo, `None`.
fn cpu_temp() -> Option<f32> {
    let t = std::fs::read_to_string("/sys/class/thermal/thermal_zone0/temp").ok()?;
    Some(t.trim().parse::<f32>().ok()? / 1000.0)
}

/// O texto do canto: "60 fps · 52 °C" (sem temperatura, só o fps).
fn stats_text(fps: f64, temp: Option<f32>) -> String {
    match temp {
        Some(t) => format!("{fps:.0} fps · {t:.0} °C"),
        None => format!("{fps:.0} fps"),
    }
}

/// Roda o jogo até L+R+START+SELECT (ou fechar). A bateria/memory card vai
/// para o disco enquanto joga e na saída.
pub fn run_game(s: &mut Session, g: &GameArgs) -> Result<GameEnd> {
    let mut core = Core::load(&g.core).with_context(|| format!("core {}", g.core.display()))?;
    std::fs::create_dir_all(&g.save_dir).ok();
    core.set_directories(&g.system_dir, &g.save_dir);
    core.init();
    let (rom_path, data) = read_rom(&g.rom, g.console)?;
    core.load_game(&rom_path, &data).map_err(|e| anyhow!("o core recusou a ROM: {e}"))?;
    let av = core.av_info();
    log::info!(
        "{} {} · {}x{} · {:.2} fps · {} Hz",
        core.system_name(),
        core.system_version(),
        av.base_width,
        av.base_height,
        av.fps,
        av.sample_rate
    );

    let save = save_path(&g.save_dir, g.console, &g.rom);
    let mut saved: Option<Vec<u8>> = None;
    if let Ok(bytes) = std::fs::read(&save) {
        core.load_sram(&bytes);
        log::info!("save carregado de {}", save.display());
        saved = Some(bytes);
    }

    let rate = av.sample_rate.round().max(8000.0) as i32;
    let audio: Option<AudioStreamOwner> = s
        .audio_sys
        .default_playback_device()
        .open_device_stream(Some(&AudioSpec::new(Some(rate), Some(2), Some(AudioFormat::S16LE))))
        .and_then(|st| st.resume().map(|_| st))
        .map_err(|e| log::warn!("sem áudio: {e}"))
        .ok();
    // ~80 ms na fila: nem falta, nem atraso que se sinta.
    let audio_cap = (rate as usize) * 80 / 1000;

    let mut video = Video::new(g.console.signal(), s.cfg.curve);
    let fps = if av.fps > 1.0 { av.fps } else { 60.0 };
    let frame_time = Duration::from_secs_f64(1.0 / fps);
    let mut next = Instant::now();
    let mut frames = 0u32;
    let mut fps_t = Instant::now();
    let mut fps_n = 0u32;
    let shooting = g.shot.is_some();
    // FPS e temperatura no canto (opção). A fonte só carrega se precisar.
    let mut stats_font = if s.cfg.show_stats { Assets::new().ok() } else { None };
    let mut stats = stats_text(fps, cpu_temp());

    let end = loop {
        if s.poll().quit {
            break GameEnd::Quit;
        }
        let input = s.input();
        if s.cfg.exit_combo_enabled() && is_exit_combo(input[0]) {
            log::info!("L+R+START+SELECT: fechando o jogo");
            break GameEnd::Back;
        }
        for (port, pad) in input.iter().enumerate().take(MAX_PADS.min(MAX_PORTS)) {
            for (bit, button) in BUTTON_BITS {
                core.set_button(port, button, pad.0 & bit != 0);
            }
        }

        core.run();
        if let Some(frame) = core.take_frame() {
            if let Err(e) = video.upload(&mut s.canvas, &frame) {
                log::warn!("{e}");
            }
        }
        if let Some(st) = &audio {
            let queued = st.queued_bytes().map(|b| b.max(0) as usize / 4).unwrap_or(0);
            if queued < audio_cap {
                let _ = st.put_data_i16(core.audio());
            }
        }

        let (ow, oh) = s.output_size();
        let rect = game_rect(ow, oh, s.cfg.aspect);
        video.draw(&mut s.canvas, rect);
        if let Some(font) = stats_font.as_mut() {
            // Em 4:3 fica na barra preta da esquerda; esticado, por cima da
            // imagem com um fundo escuro para ler.
            let scale = oh as f32 / 720.0;
            let on_bar = rect.0 as f32 >= 140.0 * scale;
            font.draw_direct(&mut s.canvas, &stats, 16.0 * scale, 14.0 * scale, 12.0 * scale, pal::GREY, !on_bar);
        }
        frames += 1;
        if frames.is_multiple_of(SAVE_CHECK_FRAMES) && !shooting {
            flush_save(&mut core, &save, &mut saved);
        }

        if let Some((path, at)) = &g.shot {
            if frames >= *at {
                crate::shot::save(&s.canvas, path)?;
                break GameEnd::Quit;
            }
        }
        s.canvas.present();

        fps_n += 1;
        if fps_t.elapsed() >= Duration::from_secs(1) {
            let measured = fps_n as f64 / fps_t.elapsed().as_secs_f64();
            stats = stats_text(measured, cpu_temp());
            if frames % 300 < 60 {
                log::info!("{stats}");
            }
            fps_t = Instant::now();
            fps_n = 0;
        }

        if !shooting {
            next += frame_time;
            let now = Instant::now();
            if next > now {
                std::thread::sleep(next - now);
            } else {
                next = now;
            }
        }
    };

    if !shooting {
        flush_save(&mut core, &save, &mut saved);
    }
    Ok(end)
}

/// `retroplay play`: abre a sessão e roda um jogo só.
pub fn play(cfg: Config, fullscreen: bool, g: GameArgs) -> Result<()> {
    let mut s = Session::new(cfg, fullscreen, g.shot.is_some())?;
    run_game(&mut s, &g)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stats_text_with_and_without_temp() {
        assert_eq!(stats_text(59.94, Some(52.4)), "60 fps · 52 °C");
        assert_eq!(stats_text(30.2, None), "30 fps");
    }
}
