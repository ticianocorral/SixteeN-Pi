//! Um jogo rodando na tela, só o jogo. Core libretro no processo, sinal
//! blargg da época, bilinear, tubo do SixteeN, controles plug and play.
//! Progresso só como no console original: bateria do cartucho ou memory
//! card do PSX, gravados assim que mudam. Sem save state.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, Context, Result};
use sdl3::audio::{AudioFormat, AudioSpec, AudioStreamOwner};
use retroplay_domain::crt::SCANLINES;
use retroplay_domain::saves::SAVE_CHECK_FRAMES;
use retroplay_domain::{is_exit_combo, save_path, AspectMode, Config, Console, Joypad, SlotAction};
use retroplay_emulation::{Core, MAX_PORTS};

use crate::pad::{BUTTON_BITS, MAX_PADS};
use crate::paint::{pal, ui_target, Assets, Painter};
use crate::session::Session;
use crate::video::{game_rect, Video};
use crate::zap::Zap;

/// Um jogo para ligar.
pub struct GameArgs {
    pub core: PathBuf,
    pub rom: PathBuf,
    pub console: Console,
    pub system_dir: PathBuf,
    pub save_dir: PathBuf,
    /// Artes (`assets/`): o cartucho do painel de "4:3 + console".
    pub media: PathBuf,
    /// Captura de teste: roda `frames` quadros, salva a tela e sai.
    pub shot: Option<(PathBuf, u32)>,
    /// Com `shot`: salvar uma sequência de tantos quadros (a cada 3), em
    /// `<nome>-00.bmp`, `<nome>-01.bmp`... Para ver animações.
    pub shot_seq: u32,
}

/// Como o jogo terminou.
#[derive(Debug, PartialEq, Eq)]
pub enum GameEnd {
    /// L+R+START+SELECT: volta para a lista.
    Back,
    /// Fechar a janela / desligar.
    Quit,
    /// Cartão tirado e A na pergunta: fecha e volta para "insira".
    Eject,
    /// Outro cartão no lugar: fecha e mostra o cartão novo sendo lido.
    Swap,
    /// Um jogo novo chegou sem cartão (app do Zaparoo no celular).
    Next { console: Console, game: PathBuf },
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
/// um save pela metade. Devolve se gravou.
fn flush_save(core: &mut Core, path: &Path, saved: &mut Option<Vec<u8>>) -> bool {
    let Some(bytes) = core.sram().filter(|b| !b.is_empty()) else {
        return false;
    };
    if saved.as_deref() == Some(&bytes[..]) {
        return false;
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
            true
        }
        Err(e) => {
            log::warn!("não deu para gravar {}: {e}", path.display());
            false
        }
    }
}

/// Tempo somado de cada parte do quadro: core, envio da imagem, desenho,
/// `present`. O pior quadro do segundo vai junto.
#[derive(Default)]
struct Prof {
    run: Duration,
    upload: Duration,
    draw: Duration,
    present: Duration,
    worst: Duration,
}

impl Prof {
    fn add(&mut self, run: Duration, upload: Duration, draw: Duration, present: Duration) {
        self.run += run;
        self.upload += upload;
        self.draw += draw;
        self.present += present;
        self.worst = self.worst.max(run + upload + draw + present);
    }

    /// "core 9,1 · envio 0,8 · desenho 2,0 · present 4,2 · pior 21 ms" (médias por quadro).
    fn text(&self, n: u32) -> String {
        let ms = |d: Duration| d.as_secs_f64() * 1000.0 / n.max(1) as f64;
        format!(
            "ms/quadro: core {:.1} · envio {:.1} · desenho {:.1} · present {:.1} · pior {:.0}",
            ms(self.run),
            ms(self.upload),
            ms(self.draw),
            ms(self.present),
            self.worst.as_secs_f64() * 1000.0
        )
    }
}

/// "jogando há 12 min" / "jogando há 1 h 05".
fn session_text(secs: u64) -> String {
    let m = secs / 60;
    if m < 60 {
        format!("jogando há {m} min")
    } else {
        format!("jogando há {} h {:02}", m / 60, m % 60)
    }
}

/// Graus por segundo do CD girando no slot: de leve.
const DISC_SPIN_DEG_S: f32 = 24.0;

/// O CD do PSX em pé no slot da barra, girando, com a metade de baixo
/// escondida dentro do console (recorte na boca do slot).
fn draw_spinning_disc(s: &mut Session, font: &mut Assets, disc: &Path, t: f32) {
    let (ow, oh) = s.output_size();
    let rect = game_rect(ow, oh, AspectMode::FourThreeConsole);
    let k = oh as f32 / 720.0;
    let ux = |x: f32| rect.2 as f32 + (x - 960.0) * k;
    let (cx, cy, d) = crate::menu::disc_in_slot();
    let g = crate::menu::SlotGeom::new();
    let (clx, cly, clw, clh) = g.disc_clip();
    let clip = sdl3::rect::Rect::new(ux(clx) as i32, (cly * k) as i32, (clw * k) as u32, (clh * k) as u32);
    s.canvas.set_clip_rect(Some(clip));
    // A textura já no tamanho em que aparece (reduzida com Lanczos), no pixel
    // inteiro: a placa só gira, não encolhe, e o CD fica nítido.
    let size = (d * k).round();
    let dst = sdl3::render::FRect::new((ux(cx) - size / 2.0).round(), (cy * k - size / 2.0).round(), size, size);
    font.draw_image_direct(&mut s.canvas, disc, (size as u32, size as u32), dst, (t * DISC_SPIN_DEG_S) as f64);
    s.canvas.set_clip_rect(None);
}

/// As linhas vivas da barra do "4:3 + console": relógio e tempo jogando no
/// alto (e o FPS embaixo delas, se ligado), "salvo às" acima do console.
fn draw_panel_live(s: &mut Session, font: &mut Assets, top: &str, stats: Option<&str>, saved: Option<&str>) {
    let (ow, oh) = s.output_size();
    let rect = game_rect(ow, oh, AspectMode::FourThreeConsole);
    let k = oh as f32 / 720.0;
    let x = rect.2 as f32 + (crate::menu::PANEL_X - 960.0) * k;
    let y = crate::menu::PANEL_LIVE_Y * k;
    font.draw_direct(&mut s.canvas, top, 16.0 * k, x, y, pal::GREY(), false);
    if let Some(st) = stats {
        font.draw_direct(&mut s.canvas, st, 16.0 * k, x, y + 24.0 * k, pal::DARK(), false);
    }
    if let Some(sv) = saved {
        font.draw_direct(&mut s.canvas, sv, 15.0 * k, x, crate::menu::PANEL_SAVED_Y * k, pal::SOFT(), false);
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

/// O painel de "4:3 + console" numa textura do tamanho da tela de 720p (só
/// a barra da direita é usada).
fn console_panel(s: &mut Session, g: &GameArgs) -> Option<sdl3::render::Texture> {
    let mut assets = Assets::new().ok()?;
    let mut tex = ui_target(&mut s.canvas).ok()?;
    let mut p = Painter::new(&mut s.canvas, &mut assets);
    crate::menu::draw_console_panel(&mut p, &g.media, g.console, &g.rom, s.cfg.zaparoo_mode);
    p.render(&mut tex).ok()?;
    Some(tex)
}

/// Copia a barra da direita do painel (x de 960 a 1280 em 720p) para o
/// lado direito da saída, ao lado do jogo.
fn draw_panel(s: &mut Session, panel: Option<&sdl3::render::Texture>) {
    let Some(tex) = panel else {
        return;
    };
    let (ow, oh) = s.output_size();
    let rect = game_rect(ow, oh, AspectMode::FourThreeConsole);
    let x = (rect.0 + rect.2 as i32) as f32;
    let src = sdl3::render::FRect::new(960.0, 0.0, 320.0, 720.0);
    let dst = sdl3::render::FRect::new(x, 0.0, ow as f32 - x, oh as f32);
    let _ = s.canvas.copy(tex, src, dst);
}

/// A pergunta do cartão tirado, por cima do jogo parado.
fn draw_close_question(s: &mut Session, font: &mut Assets) {
    let (ow, oh) = s.output_size();
    let k = oh as f32 / 720.0;
    s.canvas.set_blend_mode(sdl3::render::BlendMode::Blend);
    s.canvas.set_draw_color(sdl3::pixels::Color::RGBA(0, 0, 0, 175));
    let _ = s.canvas.fill_rect(None);
    let lines: [(&str, f32, sdl3::pixels::Color, f32); 3] = [
        ("Deseja fechar o jogo?", 40.0, pal::WHITE(), 280.0),
        ("Para continuar, reinsira o cartão.", 24.0, pal::LIGHT(), 345.0),
        ("Aperte A para fechar", 20.0, pal::SOFT(), 430.0),
    ];
    for (text, px, color, y) in lines {
        let w = font.measure(text, px * k);
        font.draw_direct(&mut s.canvas, text, px * k, (ow as f32 - w) / 2.0, y * k, color, false);
    }
}

/// Roda o jogo até L+R+START+SELECT (ou fechar). A bateria/memory card vai
/// para o disco enquanto joga e na saída. Com o Zaparoo (`zap`), o cartão
/// também manda: tirou, 3 s depois pausa e pergunta; voltou, continua.
pub fn run_game(s: &mut Session, g: &GameArgs, mut zap: Option<&mut Zap>) -> Result<GameEnd> {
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
    if audio.is_some() {
        log::info!("áudio: {} · {rate} Hz", s.audio_sys.current_audio_driver());
    }
    // ~80 ms na fila: nem falta, nem atraso que se sinta.
    let audio_cap = (rate as usize) * 80 / 1000;

    let mut video = Video::new(g.console.signal(), if s.cfg.scanlines { SCANLINES } else { 0.0 });
    let fps = if av.fps > 1.0 { av.fps } else { 60.0 };
    let frame_time = Duration::from_secs_f64(1.0 / fps);
    let mut next = Instant::now();
    let mut frames = 0u32;
    let mut fps_t = Instant::now();
    let mut fps_n = 0u32;
    // Onde vai o tempo de cada quadro, somado no segundo (vai para o log).
    let mut prof = Prof::default();
    let shooting = g.shot.is_some();
    // FPS e temperatura no canto (opção). A fonte só carrega se precisar.
    let mut stats_font = if s.cfg.show_stats { Assets::new().ok() } else { None };
    let mut stats = stats_text(fps, cpu_temp());
    // Cartão tirado há mais de 3 s: emulação parada com a pergunta na tela.
    let mut paused = false;
    let mut question_font: Option<Assets> = None;
    let mut prev_a = true;
    // "4:3 + console": o painel da direita, desenhado uma vez.
    let panel = if s.cfg.aspect == AspectMode::FourThreeConsole { console_panel(s, g) } else { None };
    let mut live_font = if panel.is_some() { Assets::new().ok() } else { None };
    // PSX no "4:3 + console": o CD em pé no slot, girando devagar.
    let spin_disc = match retroplay_domain::media_art(&g.media, g.console, &g.rom) {
        retroplay_domain::MediaArt::Photo(p) if panel.is_some() && g.console.media() == retroplay_domain::Media::Disc => Some(p),
        _ => None,
    };
    let started = Instant::now();
    let mut live_top = String::new();
    let mut saved_at: Option<String> = None;
    let mut live_tick = Instant::now() - Duration::from_secs(60);

    let end = 'game: loop {
        if s.poll().quit {
            break GameEnd::Quit;
        }
        let input = s.input();
        if s.cfg.exit_combo_enabled() && is_exit_combo(input[0]) {
            log::info!("L+R+START+SELECT: fechando o jogo");
            break GameEnd::Back;
        }
        if let Some(z) = zap.as_deref_mut() {
            for act in z.poll() {
                match act {
                    SlotAction::AskClose => {
                        log::info!("cartão fora há 3 s: pausa e pergunta");
                        paused = true;
                        prev_a = true;
                    }
                    SlotAction::Resume => {
                        log::info!("cartão voltou: continua");
                        paused = false;
                        next = Instant::now();
                    }
                    SlotAction::CloseAndInsert => break 'game GameEnd::Swap,
                    SlotAction::Boot { console, game } => break 'game GameEnd::Next { console, game },
                    SlotAction::Eject => break 'game GameEnd::Eject,
                    _ => {}
                }
            }
            let a = input[0].held(Joypad::A);
            if paused && a && !prev_a && z.slot.confirm_close() == SlotAction::Eject {
                log::info!("A na pergunta: fechando o jogo");
                break GameEnd::Eject;
            }
            prev_a = a;
        }
        if paused {
            let (ow, oh) = s.output_size();
            video.draw(&mut s.canvas, game_rect(ow, oh, s.cfg.aspect));
            draw_panel(s, panel.as_ref());
            if let (Some(font), Some(disc)) = (live_font.as_mut(), &spin_disc) {
                draw_spinning_disc(s, font, disc, started.elapsed().as_secs_f32());
            }
            if question_font.is_none() {
                question_font = Assets::new().ok();
            }
            if let Some(font) = question_font.as_mut() {
                draw_close_question(s, font);
            }
            s.canvas.present();
            std::thread::sleep(frame_time);
            continue;
        }
        for (port, pad) in input.iter().enumerate().take(MAX_PADS.min(MAX_PORTS)) {
            for (bit, button) in BUTTON_BITS {
                core.set_button(port, button, pad.0 & bit != 0);
            }
        }

        let t0 = Instant::now();
        core.run();
        let t1 = Instant::now();
        if let Some(frame) = core.take_frame() {
            if let Err(e) = video.upload(&mut s.canvas, &frame) {
                log::warn!("{e}");
            }
        }
        let t2 = Instant::now();
        if let Some(st) = &audio {
            let queued = st.queued_bytes().map(|b| b.max(0) as usize / 4).unwrap_or(0);
            if queued < audio_cap {
                let _ = st.put_data_i16(core.audio());
            }
        }

        let (ow, oh) = s.output_size();
        let rect = game_rect(ow, oh, s.cfg.aspect);
        video.draw(&mut s.canvas, rect);
        draw_panel(s, panel.as_ref());
        if let Some(font) = live_font.as_mut() {
            // O texto muda no máximo uma vez a cada 10 s.
            if live_tick.elapsed() >= Duration::from_secs(10) {
                live_top = format!("{} · {}", s.clock(), session_text(started.elapsed().as_secs()));
                live_tick = Instant::now();
            }
            let st = s.cfg.show_stats.then_some(stats.as_str());
            draw_panel_live(s, font, &live_top, st, saved_at.as_deref());
            if let Some(disc) = &spin_disc {
                // Na captura, o giro segue os quadros (a animação sai regular).
                let t = if shooting { frames as f32 / 60.0 } else { started.elapsed().as_secs_f32() };
                draw_spinning_disc(s, font, disc, t);
            }
        } else if let Some(font) = stats_font.as_mut() {
            // Em 4:3 fica na barra preta da esquerda (com o console, no alto
            // da barra da direita); esticado, por cima da imagem com um
            // fundo escuro para ler.
            let scale = oh as f32 / 720.0;
            let right = rect.0 == 0 && rect.2 < ow;
            let on_bar = right || rect.0 as f32 >= 140.0 * scale;
            let x = if right { rect.2 as f32 + 14.0 * scale } else { 14.0 * scale };
            font.draw_direct(&mut s.canvas, &stats, 16.0 * scale, x, 12.0 * scale, pal::GREY(), !on_bar);
        }
        frames += 1;
        if frames.is_multiple_of(SAVE_CHECK_FRAMES) && !shooting && flush_save(&mut core, &save, &mut saved) {
            saved_at = Some(format!("salvo às {}", s.clock()));
        }

        if let Some((path, at)) = &g.shot {
            if frames >= *at && g.shot_seq == 0 {
                crate::shot::save(&s.canvas, path)?;
                break GameEnd::Quit;
            }
            if frames >= *at && (frames - at).is_multiple_of(3) {
                let n = (frames - at) / 3;
                let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("shot");
                crate::shot::save(&s.canvas, &path.with_file_name(format!("{stem}-{n:02}.bmp")))?;
                if n + 1 >= g.shot_seq {
                    break GameEnd::Quit;
                }
            }
        }
        let t3 = Instant::now();
        s.canvas.present();
        let t4 = Instant::now();
        prof.add(t1 - t0, t2 - t1, t3 - t2, t4 - t3);

        fps_n += 1;
        if fps_t.elapsed() >= Duration::from_secs(1) {
            // Na captura o laço roda sem freio (centenas de quadros por
            // segundo): mostra o fps do jogo, o do core.
            let measured = if shooting { fps } else { fps_n as f64 / fps_t.elapsed().as_secs_f64() };
            stats = stats_text(measured, cpu_temp());
            if frames % 300 < 60 {
                log::info!("{stats} · {}", prof.text(fps_n));
            }
            prof = Prof::default();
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
    crate::paint::pal::set_theme(cfg.theme);
    let mut s = Session::new(cfg, fullscreen, g.shot.is_some())?;
    run_game(&mut s, &g, None)?;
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
