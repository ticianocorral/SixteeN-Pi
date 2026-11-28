//! Fase 0: um jogo rodando na tela, só o jogo. Core libretro no processo,
//! sinal blargg da época, bilinear, tubo do SixteeN, controles plug and
//! play, SRAM e save state na saída pelo L+R+START+SELECT.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, Context, Result};
use sdl3::audio::{AudioFormat, AudioSpec, AudioStreamOwner};
use sdl3::event::Event;
use sdl3::keyboard::Keycode;
use retroplay_domain::{is_exit_combo, Config, Console};
use retroplay_emulation::{Core, MAX_PORTS};

use crate::pad::{Pads, BUTTON_BITS, MAX_PADS};
use crate::video::{game_rect, Video};

pub struct PlayArgs {
    pub core: PathBuf,
    pub rom: PathBuf,
    pub console: Console,
    pub cfg: Config,
    pub system_dir: PathBuf,
    pub save_dir: PathBuf,
    pub fullscreen: bool,
    /// Sem janela visível: roda `frames` quadros, salva a tela e sai.
    pub shot: Option<(PathBuf, u32)>,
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

fn stem(rom: &Path) -> String {
    rom.file_stem().and_then(|s| s.to_str()).unwrap_or("jogo").to_string()
}

pub fn play(args: PlayArgs) -> Result<()> {
    let sdl = sdl3::init().map_err(|e| anyhow!("SDL: {e}"))?;
    // Renderer de hardware na ordem provada dos apps; no Pi o kmsdrm usa
    // GLES2. Vsync fora: o ritmo é o relógio do core.
    sdl3::hint::set("SDL_RENDER_DRIVER", "opengl,opengles2,gpu,software");
    // No Pi o build do SDL3 só tem kmsdrm (sem desktop).
    sdl3::hint::set("SDL_RENDER_VSYNC", "0");
    let video_sys = sdl.video().map_err(|e| anyhow!("vídeo: {e}"))?;
    let audio_sys = sdl.audio().map_err(|e| anyhow!("áudio: {e}"))?;
    let pad_sys = sdl.gamepad().map_err(|e| anyhow!("gamepad: {e}"))?;
    let mut events = sdl.event_pump().map_err(|e| anyhow!("eventos: {e}"))?;

    let (w, h) = (args.cfg.width, args.cfg.height);
    let mut builder = video_sys.window("RetroPlay_OS", w, h);
    builder.position_centered();
    if args.fullscreen {
        builder.fullscreen();
    }
    if args.shot.is_some() {
        builder.hidden();
    }
    let window = builder.build().map_err(|e| anyhow!("janela: {e}"))?;
    let mut canvas = window.into_canvas();
    log::info!("vídeo: {} | renderer: {}", video_sys.current_video_driver(), canvas.renderer_name);
    sdl.mouse().show_cursor(false);

    // --- core ------------------------------------------------------------
    let mut core = Core::load(&args.core).with_context(|| format!("core {}", args.core.display()))?;
    std::fs::create_dir_all(&args.save_dir).ok();
    core.set_directories(&args.system_dir, &args.save_dir);
    core.init();
    let (rom_path, data) = read_rom(&args.rom, args.console)?;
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

    let name = stem(&args.rom);
    let srm = args.save_dir.join(format!("{name}.srm"));
    let state = args.save_dir.join(format!("{name}.state"));
    if let Ok(bytes) = std::fs::read(&srm) {
        core.load_sram(&bytes);
    }
    if let Ok(bytes) = std::fs::read(&state) {
        if core.load_state(&bytes) {
            log::info!("estado restaurado de {}", state.display());
        }
    }

    // --- áudio -----------------------------------------------------------
    let rate = av.sample_rate.round().max(8000.0) as i32;
    let audio: Option<AudioStreamOwner> = audio_sys
        .default_playback_device()
        .open_device_stream(Some(&AudioSpec::new(Some(rate), Some(2), Some(AudioFormat::S16LE))))
        .and_then(|s| s.resume().map(|_| s))
        .map_err(|e| log::warn!("sem áudio: {e}"))
        .ok();
    // ~80 ms na fila: nem falta, nem atraso que se sinta.
    let audio_cap = (rate as usize) * 80 / 1000;

    // --- loop ------------------------------------------------------------
    let mut video = Video::new(args.console.signal());
    let mut pads = Pads::default();
    pads.sync(&pad_sys);
    let fps = if av.fps > 1.0 { av.fps } else { 60.0 };
    let frame_time = Duration::from_secs_f64(1.0 / fps);
    let mut next = Instant::now();
    let mut frames = 0u32;
    let mut fps_t = Instant::now();
    let mut fps_n = 0u32;

    'run: loop {
        for ev in events.poll_iter() {
            match ev {
                Event::Quit { .. } => break 'run,
                Event::KeyDown { keycode: Some(Keycode::Escape), .. } => break 'run,
                Event::GamepadAdded { .. } | Event::GamepadRemoved { .. } => pads.sync(&pad_sys),
                _ => {}
            }
        }

        let input = pads.read(&events.keyboard_state());
        if args.cfg.exit_combo_enabled() && is_exit_combo(input[0]) {
            log::info!("L+R+START+SELECT: salvando e saindo");
            break 'run;
        }
        for (port, pad) in input.iter().enumerate().take(MAX_PADS.min(MAX_PORTS)) {
            for (bit, button) in BUTTON_BITS {
                core.set_button(port, button, pad.0 & bit != 0);
            }
        }

        core.run();
        if let Some(frame) = core.take_frame() {
            if let Err(e) = video.upload(&mut canvas, &frame) {
                log::warn!("{e}");
            }
        }
        if let Some(s) = &audio {
            let queued = s.queued_bytes().map(|b| b.max(0) as usize / 4).unwrap_or(0);
            if queued < audio_cap {
                let _ = s.put_data_i16(core.audio());
            }
        }

        let (ow, oh) = canvas.output_size().unwrap_or((w, h));
        video.draw(&mut canvas, game_rect(ow, oh, args.cfg.aspect));
        frames += 1;

        if let Some((path, at)) = &args.shot {
            if frames >= *at {
                let s = canvas
                    .read_pixels(None::<sdl3::rect::Rect>)
                    .map_err(|e| anyhow!("lendo a tela: {e}"))?;
                s.save_bmp(path).map_err(|e| anyhow!("salvando {}: {e}", path.display()))?;
                log::info!("tela salva em {}", path.display());
                break 'run;
            }
        }
        canvas.present();

        fps_n += 1;
        if fps_t.elapsed() >= Duration::from_secs(5) {
            log::info!("{:.1} fps", fps_n as f64 / fps_t.elapsed().as_secs_f64());
            fps_t = Instant::now();
            fps_n = 0;
        }

        if args.shot.is_none() {
            next += frame_time;
            let now = Instant::now();
            if next > now {
                std::thread::sleep(next - now);
            } else {
                next = now;
            }
        }
    }

    // --- saída: SRAM e save state ---------------------------------------
    if let Some(bytes) = core.sram().filter(|b| !b.is_empty()) {
        std::fs::write(&srm, bytes).with_context(|| format!("gravando {}", srm.display()))?;
    }
    if args.shot.is_none() {
        if let Some(bytes) = core.save_state() {
            std::fs::write(&state, bytes).with_context(|| format!("gravando {}", state.display()))?;
            log::info!("estado salvo em {}", state.display());
        }
    }
    Ok(())
}
