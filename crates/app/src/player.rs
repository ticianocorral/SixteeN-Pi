//! Um jogo rodando na tela, só o jogo. Core libretro no processo,
//! bilinear, curva do tubo, controles plug and play.
//! Progresso só como no console original: bateria do cartucho ou memory
//! card do PSX, gravados assim que mudam. Sem save state.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, Context, Result};
use sdl3::audio::{AudioFormat, AudioSpec, AudioStreamOwner};
use retroplay_domain::saves::SAVE_CHECK_FRAMES;
use retroplay_domain::{is_exit_combo, save_path, AspectMode, Config, Console, ExitPrompt, Joypad, PromptStep, ResetHold, SlotAction};
use retroplay_emulation::{Core, MAX_PORTS, MEMORY_SAVE_RAM, MEMORY_SYSTEM_RAM};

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
pub(crate) fn read_rom(rom: &Path, console: Console) -> Result<(PathBuf, Vec<u8>)> {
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
/// `present` e o RetroAchievements (eventos e avaliação). O pior quadro do
/// segundo vai junto.
#[derive(Default)]
struct Prof {
    ra: Duration,
    run: Duration,
    upload: Duration,
    draw: Duration,
    present: Duration,
    worst: Duration,
    /// O do RetroAchievements no quadro em curso (entra no pior).
    ra_frame: Duration,
}

impl Prof {
    fn add_ra(&mut self, d: Duration) {
        self.ra += d;
        self.ra_frame += d;
    }

    fn add(&mut self, run: Duration, upload: Duration, draw: Duration, present: Duration) {
        self.run += run;
        self.upload += upload;
        self.draw += draw;
        self.present += present;
        self.worst = self.worst.max(run + upload + draw + present + std::mem::take(&mut self.ra_frame));
    }

    /// "core 9,1 · envio 0,8 · desenho 2,0 · present 4,2 · pior 21 ms" (médias por quadro).
    fn text(&self, n: u32) -> String {
        let ms = |d: Duration| d.as_secs_f64() * 1000.0 / n.max(1) as f64;
        format!(
            "ms/quadro: core {:.1} · envio {:.1} · desenho {:.1} · present {:.1} · ra {:.2} · pior {:.0}",
            ms(self.run),
            ms(self.upload),
            ms(self.draw),
            ms(self.present),
            ms(self.ra),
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
/// alto; embaixo do console, o FPS e as medidas (se ligado).
fn draw_panel_live(s: &mut Session, font: &mut Assets, top: &str, stats: Option<&str>) {
    let (ow, oh) = s.output_size();
    let rect = game_rect(ow, oh, AspectMode::FourThreeConsole);
    let k = oh as f32 / 720.0;
    let x = rect.2 as f32 + (crate::menu::PANEL_X - 960.0) * k;
    let y = crate::menu::PANEL_LIVE_Y * k;
    font.draw_direct(&mut s.canvas, top, 16.0 * k, x, y, pal::GREY(), false);
    // Embaixo do console, alinhadas à direita: FPS, temperatura, CPU e RAM.
    let right = x + crate::menu::PANEL_W * k;
    let mut sy = crate::menu::PANEL_STATS_Y;
    if let Some(st) = stats {
        for line in st.lines() {
            let px = 16.0 * k;
            font.draw_direct(&mut s.canvas, line, px, right - font.measure(line, px), sy * k, pal::DARK(), false);
            sy += 19.0;
        }
    }
}

/// Temperatura do processador em °C (no Pi, `thermal_zone0`). Fora do
/// Linux, ou sem o arquivo, `None`.
fn cpu_temp() -> Option<f32> {
    let t = std::fs::read_to_string("/sys/class/thermal/thermal_zone0/temp").ok()?;
    Some(t.trim().parse::<f32>().ok()? / 1000.0)
}

/// O texto do canto, em duas linhas: "60 fps · 52 °C" e "1400 MHz · 612
/// MB livres". O que não der para ler (fora do Pi) fica de fora.
fn stats_text(fps: f64, temp: Option<f32>, mhz: Option<u64>, ram_free: Option<u64>) -> String {
    let mut first = format!("{fps:.0} fps");
    if let Some(t) = temp {
        first += &format!(" · {t:.0} °C");
    }
    let second = [mhz.map(|m| format!("{m} MHz")), ram_free.map(|b| format!("{} MB livres", b / (1024 * 1024)))]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ");
    if second.is_empty() {
        first
    } else {
        format!("{first}\n{second}")
    }
}

/// As medidas do Pi agora, no texto do canto.
fn stats_now(fps: f64) -> String {
    stats_text(fps, cpu_temp(), crate::sysinfo::cpu_mhz(), crate::sysinfo::mem_available())
}

/// O painel de "4:3 + console" numa textura do tamanho da tela de 720p (só
/// a barra da direita é usada).
/// `assets` fica de um desenho para o outro: a capa, a logo e os ícones já
/// carregados (e reduzidos) não voltam a sair do disco quando só a seção
/// das conquistas muda. `old` = a textura do painel anterior, reaproveitada.
fn console_panel(
    s: &mut Session,
    g: &GameArgs,
    ra: Option<&crate::menu::RaPanel>,
    assets: &mut Option<Assets>,
    old: Option<sdl3::render::Texture>,
) -> Option<sdl3::render::Texture> {
    if assets.is_none() {
        *assets = Assets::new().ok();
    }
    let assets = assets.as_mut()?;
    let mut tex = match old {
        Some(t) => t,
        None => ui_target(&mut s.canvas).ok()?,
    };
    let mut p = Painter::new(&mut s.canvas, assets);
    crate::menu::draw_console_panel(&mut p, &g.media, g.console, &g.rom, s.cfg.zaparoo_mode, ra);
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

/// Quanto tempo o aviso de conquista fica no painel (ou no alto da tela).
const RA_NOTE: Duration = Duration::from_secs(6);
/// Quanto tempo fica um aviso de leaderboard no alto da tela.
const RA_MSG: Duration = Duration::from_secs(3);

/// As opções que este app fixa no core, para conferir com a lista do
/// rcheevos do que não vale em hardcore.
fn fixed_core_options(console: Console) -> &'static [(&'static str, &'static str)] {
    match console {
        // A intro da BIOS (o logo da Sony e o do PlayStation) antes do jogo,
        // como no console; sem o quadriculado do dithering (ampliado na TV
        // ele vira granulado).
        Console::Psx => &[("pcsx_rearmed_show_bios_bootlogo", "enabled"), ("pcsx_rearmed_dithering", "disabled")],
        _ => &[],
    }
}

/// Um quadro do jogo sem os controles: em hardcore o rcheevos limita pausas
/// seguidas, e aí a caixa de sair fica por cima do jogo rodando.
#[allow(clippy::too_many_arguments)]
fn run_unattended(
    core: &mut Core,
    video: &mut Video,
    canvas: &mut sdl3::render::WindowCanvas,
    audio: Option<&AudioStreamOwner>,
    audio_cap: usize,
    ra: Option<&crate::ra::Play>,
) {
    for port in 0..MAX_PADS.min(MAX_PORTS) {
        for (_, button) in BUTTON_BITS {
            core.set_button(port, button, false);
        }
    }
    core.run();
    if let Some(frame) = core.take_frame() {
        if let Err(e) = video.upload(canvas, &frame) {
            log::warn!("{e}");
        }
    }
    if let Some(a) = ra {
        a.do_frame();
    }
    if let Some(st) = audio {
        let queued = st.queued_bytes().map(|b| b.max(0) as usize / 4).unwrap_or(0);
        if queued < audio_cap {
            let _ = st.put_data_i16(core.audio());
        }
    }
}

/// O que a seção de conquistas do painel mostra agora.
fn ra_panel(a: &crate::ra::Play, note: Option<&RaNote>) -> crate::menu::RaPanel {
    let mut badges: Vec<(String, bool)> = a.badges().into_iter().map(|b| (b.name, b.earned)).collect();
    // As ganhas primeiro, depois as que faltam.
    badges.sort_by_key(|(_, earned)| !*earned);
    let badges = badges
        .into_iter()
        .take(6)
        .map(|(name, earned)| {
            let path = if earned {
                crate::ra::badge_path(&name)
            } else {
                crate::ra::badge_path(&format!("{name}_lock")).or_else(|| crate::ra::badge_path(&name))
            };
            (path, earned)
        })
        .collect();
    crate::menu::RaPanel {
        summary: a.summary(),
        badges,
        unlock: note.map(|n| (n.title.clone(), n.desc.clone(), n.points, crate::ra::badge_path(&n.badge))),
    }
}

/// Uma conquista que acabou de sair, para o aviso.
struct RaNote {
    title: String,
    desc: String,
    points: u32,
    badge: String,
    since: Instant,
}

/// No máximo quanto tempo o CD segue girando esperando a imagem do PSX.
const DISC_BOOT_MAX: Duration = Duration::from_secs(8);

/// Desenha uma caixa (`exit_modal`) por cima do quadro já na tela, numa
/// camada transparente criada uma vez.
fn draw_overlay(
    s: &mut Session,
    font: &mut Option<Assets>,
    layer: &mut Option<sdl3::render::Texture>,
    f: impl FnOnce(&mut Painter),
) {
    if font.is_none() {
        *font = Assets::new().ok();
    }
    if layer.is_none() {
        *layer = ui_target(&mut s.canvas).ok().map(|mut t| {
            t.set_blend_mode(sdl3::render::BlendMode::Blend);
            t
        });
    }
    if let (Some(font), Some(layer)) = (font.as_mut(), layer.as_mut()) {
        let mut p = Painter::new(&mut s.canvas, font);
        f(&mut p);
        if let Err(e) = p.render_overlay(layer) {
            log::warn!("{e}");
        }
        let _ = s.canvas.copy(&*layer, None, None);
    }
}

/// `retro_*` do core, do `dlopen` até `retro_load_game`. Devolve também os
/// bytes da ROM, que precisam viver tanto quanto o core.
fn load_core(g: &GameArgs) -> Result<(Vec<u8>, Core)> {
    let t_load = Instant::now();
    let mut core = Core::load(&g.core).with_context(|| format!("core {}", g.core.display()))?;
    std::fs::create_dir_all(&g.save_dir).ok();
    core.set_directories(&g.system_dir, &g.save_dir);
    // No PSX, as opções vão antes do `init`: o pcsx_rearmed lê a BIOS (e
    // mostra a intro) dentro do `retro_init`; definido depois, não vale. O
    // valor fixado aqui fica por cima do padrão que o core declara. A intro
    // precisa da BIOS de verdade em `bios/`; com a HLE o core pula direto
    // para o jogo.
    for (key, value) in fixed_core_options(g.console) {
        core.set_variable(key, value);
    }
    core.init();
    let (rom_path, data) = read_rom(&g.rom, g.console)?;
    let t_init = t_load.elapsed();
    core.load_game(&rom_path, &data).map_err(|e| anyhow!("o core recusou a ROM: {e}"))?;
    log::info!("carregou em {:?} (core e init {:?})", t_load.elapsed(), t_init);
    Ok((data, core))
}

/// Só para atravessar a thread do carregamento.
struct SendBox<T>(T);
// SAFETY: o `Core` guarda ponteiros para o próprio estado e para a biblioteca
// (sem estado preso à thread: o estado dos callbacks é posto a cada chamada
// por `Core::enter`), e só uma thread usa o core por vez: esta carrega e, ao
// terminar, entrega para a thread do jogo.
unsafe impl<T> Send for SendBox<T> {}

type Loaded = (Vec<u8>, Core, Instant, Option<(Assets, sdl3::render::Texture)>);

/// Carrega o core numa thread e, até acabar, desenha a tela de entrada da
/// mídia (a mesma do menu, no tempo em que ela parou), para o cartucho e o
/// CD não travarem. `None` se o jogador fechou a janela no meio.
fn load_animated(s: &mut Session, g: &GameArgs) -> Result<Option<Loaded>> {
    let started = Instant::now();
    if g.shot.is_some() {
        return load_core(g).map(|(d, c)| Some((d, c, started, None)));
    }
    let title = retroplay_domain::library::display_title(&g.rom);
    let sub = {
        let t = retroplay_domain::InfoTable::load(&g.media.join(g.console.dir_name()).join("infos"));
        crate::menu::insert_sub(t.get(&g.rom), g.console, &g.rom)
    };
    let mut gfx = Assets::new().ok().zip(ui_target(&mut s.canvas).ok());
    let mut quit = false;
    let res = std::thread::scope(|sc| {
        let h = sc.spawn(|| load_core(g).map(SendBox));
        while !h.is_finished() {
            if s.poll().quit {
                quit = true;
                break;
            }
            if let Some((font, layer)) = gfx.as_mut() {
                let t = crate::menu::INSERT_S + started.elapsed().as_secs_f32();
                let mut p = Painter::new(&mut s.canvas, font);
                crate::menu::draw_insert_screen(&mut p, &g.media, t, g.console, &g.rom, &title, &sub);
                if p.render(layer).is_ok() {
                    let _ = s.canvas.copy(&*layer, None, None);
                }
                s.canvas.present();
            }
            std::thread::sleep(Duration::from_millis(8));
        }
        h.join()
    });
    let loaded = match res {
        Ok(r) => r?.0,
        Err(_) => bail!("o carregamento do core caiu"),
    };
    if quit {
        return Ok(None);
    }
    Ok(Some((loaded.0, loaded.1, started, gfx)))
}

/// Roda o jogo até L+R+START+SELECT (ou fechar). A bateria/memory card vai
/// para o disco enquanto joga e na saída. Com o Zaparoo (`zap`), o cartão
/// também manda: tirou, 3 s depois pausa e pergunta; voltou, continua.
pub fn run_game(s: &mut Session, g: &GameArgs, mut zap: Option<&mut Zap>) -> Result<GameEnd> {
    // O core carrega numa thread, e a tela de entrada do cartucho/CD segue
    // animada enquanto isso (ler a BIOS e o disco leva alguns segundos no Pi,
    // e a tela parava no meio do giro).
    let Some((_rom, mut core, load_started, load_gfx)) = load_animated(s, g)? else {
        return Ok(GameEnd::Quit);
    };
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

    let mut video = Video::new(g.console.signal(), s.cfg.curve);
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
    let mut stats = stats_now(fps);
    // Cartão tirado há mais de 3 s: emulação parada com a pergunta na tela.
    let mut paused = false;
    let mut question_font: Option<Assets> = None;
    let mut prev_a = true;
    // L+R+START+SELECT: a caixa "Sair do jogo?" com o jogo parado. O
    // atalho só abre de novo depois de solto.
    let mut prompt: Option<ExitPrompt> = None;
    let mut combo_held = true;
    let mut prompt_layer: Option<sdl3::render::Texture> = None;
    // R + SELECT por 3 s: reinicia o jogo, com um aviso por um instante.
    let mut reset_hold = ResetHold::default();
    let mut reset_toast: Option<Instant> = None;
    // "4:3 + console": o painel da direita, desenhado uma vez.
    let console_layout = s.cfg.aspect == AspectMode::FourThreeConsole;
    let mut panel_assets: Option<Assets> = None;
    let mut panel = if console_layout { console_panel(s, g, None, &mut panel_assets, None) } else { None };
    // RetroAchievements: com a conta conectada (e fora da captura de tela),
    // o hash sai numa thread; pronto, abre o `rc_client` aqui na thread do
    // jogo, que entra com o token e carrega o jogo.
    let core_name = g.core.file_stem().and_then(|n| n.to_str()).unwrap_or("").trim_end_matches("_libretro").to_string();
    crate::ra::set_core(&core_name, core.system_version());
    let ra_account = crate::ra::load_account().filter(|_| !shooting);
    let mut ra_hash = ra_account.as_ref().map(|_| crate::ra::hash_in_background(&g.rom, g.console));
    // Hardcore só com o core e as opções que o RA aceita.
    let ra_console = crate::ra::console_id(g.console);
    let ra_hardcore = retroplay_ra::client::system_allowed(core.system_name(), ra_console)
        && fixed_core_options(g.console).iter().all(|(k, v)| {
            let ok = retroplay_ra::client::setting_allowed(core.system_name(), ra_console, k, v);
            if !ok {
                log::warn!("ra: {k}={v} não vale em hardcore");
            }
            ok
        });
    // Ao carregar o jogo: um aviso de que as conquistas estão valendo e em
    // que modo (o RetroAchievements pede que o modo apareça no jogo).
    let mut ra_hello: Option<(String, Instant)> = None;
    let mut ra: Option<crate::ra::Play> = None;
    let mut ra_badges: Option<std::sync::mpsc::Receiver<()>> = None;
    let mut ra_notes: std::collections::VecDeque<RaNote> = Default::default();
    // Leaderboards: os avisos (começou, falhou, enviado) e os contadores.
    let mut ra_msgs: std::collections::VecDeque<(String, Option<Instant>)> = Default::default();
    let mut ra_trackers: std::collections::BTreeMap<u32, String> = Default::default();
    let mut ra_challenges: std::collections::BTreeMap<u32, String> = Default::default();
    let mut ra_progress: Option<(String, Instant)> = None;
    let mut ra_dirty = false;
    // Pausa em hardcore: se o rcheevos não deixar agora, a caixa de sair (ou
    // a do cartão) fica por cima do jogo rodando.
    let mut live_pause = false;
    let mut ra_rp_log = Instant::now();
    let mut live_font = if panel.is_some() { Assets::new().ok() } else { None };
    // PSX no "4:3 + console": o CD em pé no slot, girando devagar.
    let spin_disc = match retroplay_domain::media_art(&g.media, g.console, &g.rom) {
        retroplay_domain::MediaArt::Photo(p) if panel.is_some() && g.console.media() == retroplay_domain::Media::Disc => Some(p),
        _ => None,
    };
    let started = load_started;
    // PSX: enquanto o core ainda está com a tela preta (carregando, antes
    // do fade da BIOS), o CD segue girando como na tela de entrada, até a
    // imagem aparecer (no máximo `DISC_BOOT_MAX`).
    let mut booting = g.console.media() == retroplay_domain::Media::Disc && !shooting;
    let mut boot_gfx = load_gfx;
    let boot_title = retroplay_domain::library::display_title(&g.rom);
    let boot_sub = {
        let t = retroplay_domain::InfoTable::load(&g.media.join(g.console.dir_name()).join("infos"));
        crate::menu::insert_sub(t.get(&g.rom), g.console, &g.rom)
    };
    let mut live_top = String::new();
    let mut live_tick = Instant::now() - Duration::from_secs(60);

    let end = 'game: loop {
        if s.poll().quit {
            break GameEnd::Quit;
        }
        // RetroAchievements: o hash pronto abre a sessão; depois, a cada
        // volta, as respostas do servidor e os eventos.
        let t_ra = Instant::now();
        if let (Some(rx), Some(acc)) = (&ra_hash, &ra_account) {
            match rx.try_recv() {
                Ok(Ok(hash)) => {
                    log::info!("ra: hash {hash}");
                    let mem = [MEMORY_SAVE_RAM, 1, MEMORY_SYSTEM_RAM, 3]
                        .map(|id| core.memory_ptr(id).map(|(p, n)| (p as *mut u8, n)).unwrap_or((std::ptr::null_mut(), 0)));
                    // SAFETY: o libretro mantém essas regiões vivas enquanto o
                    // jogo estiver carregado, e a `Play` sai antes do core.
                    ra = unsafe { crate::ra::Play::start(acc, &hash, g.console, mem, ra_hardcore) };
                    ra_hash = None;
                }
                Ok(Err(e)) => {
                    log::warn!("ra: hash: {e}");
                    ra_hash = None;
                }
                Err(_) => {}
            }
        }
        if let Some(a) = ra.as_mut() {
            for e in a.pump() {
                use retroplay_ra::client::Event;
                match e {
                    Event::GameLoaded(Ok(())) => {
                        let mode = if a.hardcore() { "hardcore" } else { "softcore" };
                        let (got, total, _, _) = a.summary();
                        let title = a.game().map(|g| g.title).unwrap_or_default();
                        log::info!("ra: {title} · {mode} · {got} de {total}");
                        ra_hello = Some((
                            if total == 0 {
                                "RetroAchievements · jogo sem conquistas".to_string()
                            } else {
                                format!("RetroAchievements · {mode} · {got} de {total}")
                            },
                            Instant::now(),
                        ));
                        ra_badges = Some(crate::ra::fetch_badges(a.badges().into_iter().map(|b| b.name).collect()));
                        ra_dirty = true;
                    }
                    Event::Unlock { id, title, description, badge, points } => {
                        log::info!("ra: conquista {id} \"{title}\" (+{points})");
                        ra_notes.push_back(RaNote { title, desc: description, points, badge, since: Instant::now() });
                        ra_dirty = true;
                    }
                    Event::GameCompleted => ra_msgs.push_back(("Todas as conquistas do jogo!".into(), None)),
                    Event::LeaderboardStarted { title, .. } => ra_msgs.push_back((format!("Leaderboard: {title}"), None)),
                    Event::LeaderboardFailed { title, .. } => ra_msgs.push_back((format!("Leaderboard perdida: {title}"), None)),
                    Event::LeaderboardSubmitted { title, score, .. } => {
                        log::info!("ra: leaderboard \"{title}\": {score}");
                        ra_msgs.push_back((format!("{title}: {score}"), None));
                    }
                    Event::Scoreboard { rank, entries, .. } if rank > 0 => {
                        ra_msgs.push_back((format!("Posição {rank} de {entries}"), None));
                    }
                    Event::TrackerShow { id, display } | Event::TrackerUpdate { id, display } => {
                        ra_trackers.insert(id, display);
                    }
                    Event::TrackerHide { id } => {
                        ra_trackers.remove(&id);
                    }
                    Event::ChallengeShow { id, title, .. } => {
                        ra_challenges.insert(id, title);
                    }
                    Event::ChallengeHide { id } => {
                        ra_challenges.remove(&id);
                    }
                    Event::Progress { title, display, .. } => ra_progress = Some((format!("{title}: {display}"), Instant::now())),
                    Event::ProgressHide => ra_progress = None,
                    Event::Reset => {
                        log::info!("ra: o rcheevos pediu reset");
                        core.reset();
                    }
                    _ => {}
                }
            }
        }
        if ra_badges.as_ref().is_some_and(|rx| rx.try_recv().is_ok()) {
            ra_badges = None;
            ra_dirty = true;
        }
        prof.add_ra(t_ra.elapsed());
        let input = s.input();
        let combo = s.cfg.exit_combo_enabled() && is_exit_combo(input[0]);
        if combo && !combo_held && prompt.is_none() && !paused {
            log::info!("L+R+START+SELECT: pergunta se sai do jogo");
            prompt = Some(ExitPrompt::open(input[0]));
            live_pause = ra.as_ref().is_some_and(|a| !a.can_pause());
            if live_pause {
                log::info!("ra: pausa limitada em hardcore; o jogo segue por trás da caixa");
            }
        }
        combo_held = combo;
        if let Some(pr) = prompt.as_mut() {
            match pr.step(input[0]) {
                PromptStep::Exit => {
                    log::info!("sair confirmado: fechando o jogo");
                    break GameEnd::Back;
                }
                PromptStep::Resume => {
                    prompt = None;
                    next = Instant::now();
                }
                PromptStep::Stay => {}
            }
        }
        if let Some(pr) = prompt {
            if live_pause {
                run_unattended(&mut core, &mut video, &mut s.canvas, audio.as_ref(), audio_cap, ra.as_ref());
            } else if let Some(a) = &ra {
                a.idle();
            }
            let (ow, oh) = s.output_size();
            video.draw(&mut s.canvas, game_rect(ow, oh, s.cfg.aspect));
            draw_panel(s, panel.as_ref());
            draw_overlay(s, &mut question_font, &mut prompt_layer, |p| crate::exit_modal::draw(p, pr.exit));
            s.canvas.present();
            std::thread::sleep(frame_time);
            continue;
        }
        if prompt.is_none() && !paused && reset_hold.update(input[0], started.elapsed().as_secs_f32()) {
            log::info!("R + SELECT por 3 s: reiniciando o jogo");
            core.reset();
            if let Some(a) = &ra {
                a.reset();
            }
            reset_toast = Some(Instant::now());
        }
        if let Some(z) = zap.as_deref_mut() {
            for act in z.poll() {
                match act {
                    SlotAction::AskClose => {
                        log::info!("cartão fora há 3 s: pausa e pergunta");
                        paused = true;
                        live_pause = ra.as_ref().is_some_and(|a| !a.can_pause());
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
            if live_pause {
                run_unattended(&mut core, &mut video, &mut s.canvas, audio.as_ref(), audio_cap, ra.as_ref());
            } else if let Some(a) = &ra {
                a.idle();
            }
            let (ow, oh) = s.output_size();
            video.draw(&mut s.canvas, game_rect(ow, oh, s.cfg.aspect));
            draw_panel(s, panel.as_ref());
            if let (Some(font), Some(disc)) = (live_font.as_mut(), &spin_disc) {
                draw_spinning_disc(s, font, disc, started.elapsed().as_secs_f32());
            }
            draw_overlay(s, &mut question_font, &mut prompt_layer, crate::exit_modal::draw_card_out);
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
        // RetroAchievements: o rcheevos avalia este quadro na memória do core.
        if let Some(a) = &ra {
            let t = Instant::now();
            a.do_frame();
            prof.add_ra(t.elapsed());
            // O rich presence vai ao site no ping do rcheevos; aqui só no log.
            if ra_rp_log.elapsed() >= Duration::from_secs(120) {
                ra_rp_log = Instant::now();
                if let Some(t) = a.rich_presence() {
                    log::info!("ra: rich presence: {t}");
                }
            }
        }
        // O aviso da vez: o primeiro da fila, por `RA_NOTE`; depois o próximo.
        if let Some(n) = ra_notes.front_mut() {
            if n.since.elapsed() >= RA_NOTE {
                ra_notes.pop_front();
                if let Some(next) = ra_notes.front_mut() {
                    next.since = Instant::now();
                }
                ra_dirty = true;
            }
        }
        if ra_dirty && console_layout {
            ra_dirty = false;
            if let Some(a) = &ra {
                let t = Instant::now();
                panel = console_panel(s, g, Some(&ra_panel(a, ra_notes.front())), &mut panel_assets, panel.take());
                log::info!("ra: painel redesenhado em {:?}", t.elapsed());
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
            draw_panel_live(s, font, &live_top, st);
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
            for (i, line) in stats.lines().enumerate() {
                font.draw_direct(&mut s.canvas, line, 16.0 * scale, x, (12.0 + 20.0 * i as f32) * scale, pal::GREY(), !on_bar);
            }
        }
        if booting {
            if !video.dark || started.elapsed() > DISC_BOOT_MAX {
                booting = false;
            } else {
                if boot_gfx.is_none() {
                    boot_gfx = Assets::new().ok().zip(ui_target(&mut s.canvas).ok());
                }
                if let Some((font, layer)) = boot_gfx.as_mut() {
                    let t = crate::menu::INSERT_S + started.elapsed().as_secs_f32();
                    let mut p = Painter::new(&mut s.canvas, font);
                    crate::menu::draw_insert_screen(&mut p, &g.media, t, g.console, &g.rom, &boot_title, &boot_sub);
                    if p.render(layer).is_ok() {
                        let _ = s.canvas.copy(&*layer, None, None);
                    }
                }
            }
        }
        if let Some((text, t)) = &ra_hello {
            if t.elapsed() < Duration::from_secs(4) {
                let text = text.clone();
                draw_overlay(s, &mut question_font, &mut prompt_layer, |p| crate::exit_modal::draw_toast(p, &text));
            } else {
                ra_hello = None;
            }
        }
        // Sem o painel (4:3 ou esticado), a conquista avisa no alto da tela.
        let mut top_busy = ra_hello.is_some();
        if !console_layout && !top_busy {
            if let Some(n) = ra_notes.front() {
                let text = format!("Conquista: {} (+{})", n.title, n.points);
                draw_overlay(s, &mut question_font, &mut prompt_layer, |p| crate::exit_modal::draw_toast(p, &text));
                top_busy = true;
            }
        }
        // Os avisos das leaderboards, um por vez, quando o alto está livre.
        if !top_busy {
            if let Some((text, since)) = ra_msgs.front_mut() {
                let t = *since.get_or_insert_with(Instant::now);
                if t.elapsed() < RA_MSG {
                    let text = text.clone();
                    draw_overlay(s, &mut question_font, &mut prompt_layer, |p| crate::exit_modal::draw_toast(p, &text));
                } else {
                    ra_msgs.pop_front();
                }
            }
        }
        // Os contadores das leaderboards em andamento, os desafios armados e
        // o progresso da conquista medida, no canto de baixo.
        if ra_progress.as_ref().is_some_and(|(_, t)| t.elapsed() >= RA_MSG) {
            ra_progress = None;
        }
        if !ra_trackers.is_empty() || !ra_challenges.is_empty() || ra_progress.is_some() {
            let lines: Vec<String> = ra_trackers
                .values()
                .cloned()
                .chain(ra_challenges.values().map(|t| format!("Desafio: {t}")))
                .chain(ra_progress.iter().map(|(t, _)| t.clone()))
                .collect();
            draw_overlay(s, &mut question_font, &mut prompt_layer, |p| crate::exit_modal::draw_trackers(p, &lines));
        }
        if let Some(t) = reset_toast {
            if t.elapsed() < Duration::from_millis(1800) {
                draw_overlay(s, &mut question_font, &mut prompt_layer, |p| crate::exit_modal::draw_toast(p, "Jogo reiniciado"));
            } else {
                reset_toast = None;
            }
        }
        frames += 1;
        if frames.is_multiple_of(SAVE_CHECK_FRAMES) && !shooting {
            flush_save(&mut core, &save, &mut saved);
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
            stats = stats_now(measured);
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
    // A sessão do RA sai antes do core (a memória mapeada é dele).
    drop(ra);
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
        assert_eq!(stats_text(59.94, Some(52.4), None, None), "60 fps · 52 °C");
        assert_eq!(stats_text(30.2, None, None, None), "30 fps");
        assert_eq!(
            stats_text(60.0, Some(55.0), Some(1400), Some(612 * 1024 * 1024)),
            "60 fps · 55 °C\n1400 MHz · 612 MB livres"
        );
    }
}
