//! Um jogo rodando na tela, só o jogo. Core libretro no processo,
//! bilinear, curva do tubo, controles plug and play.
//! Progresso só como no console original: bateria do cartucho, gravada assim que muda. Sem save state.

use std::io::Read;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, Context, Result};
use sdl3::audio::{AudioFormat, AudioSpec, AudioStreamOwner};
use retroplay_domain::history::{history_dir, history_path, stopwatch, Date, History};
use retroplay_domain::saves::SAVE_CHECK_FRAMES;
use retroplay_domain::{has_battery, is_exit_combo, save_path, AspectMode, Config, Console, ExitPrompt, Joypad, PromptStep, ResetHold, SlotAction};
use retroplay_emulation::{Core, Frame, MAX_PORTS, MEMORY_SAVE_RAM};

use crate::pad::{BUTTON_BITS, MAX_PADS};
use crate::paint::{pal, scaled_target, ui_target, Assets, Painter};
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

/// Lê a ROM. Um `.zip` entrega o primeiro arquivo com extensão do console;
/// um `.sixt` (o contêiner do SixteeN), o bloco da ROM.
pub(crate) fn read_rom(rom: &Path, console: Console) -> Result<(PathBuf, Vec<u8>)> {
    if retroplay_domain::sixt::is_sixt(rom) {
        let s = retroplay_domain::sixt::Sixt::open(rom).with_context(|| format!("abrindo {}", rom.display()))?;
        let data = s.rom().with_context(|| format!("lendo a ROM de {}", rom.display()))?;
        // O core vê o nome original da ROM (alguns olham a extensão).
        let name = s
            .manifest()
            .ok()
            .map(|m| m.rom_name)
            .filter(|n| !n.is_empty() && !n.contains('/') && !n.contains('\\'))
            .unwrap_or_else(|| {
                let stem = rom.file_stem().and_then(|s| s.to_str()).unwrap_or("rom");
                let ext = console.extensions().first().copied().unwrap_or("bin");
                format!("{stem}.{ext}")
            });
        return Ok((rom.with_file_name(name), data));
    }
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
    // Compara direto na memória do core: só copia quando mudou (antes era
    // uma cópia da SRAM inteira a cada 2 s, mudando ou não).
    let mut changed = false;
    core.with_memory(MEMORY_SAVE_RAM, |b| changed = !b.is_empty() && saved.as_deref() != Some(b));
    if !changed {
        return false;
    }
    let Some(bytes) = core.sram().filter(|b| !b.is_empty()) else {
        return false;
    };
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

/// De quanto em quanto tempo a história vai para o disco com o jogo
/// ligado: no Pi a energia pode cair a qualquer hora.
const HISTORY_EVERY: Duration = Duration::from_secs(60);

/// Conta o tempo da partida (parado numa pergunta não conta) e grava a
/// história do jogo.
struct PlayClock {
    path: PathBuf,
    /// A história antes desta partida.
    before: History,
    /// `false`: captura, ou o arquivo não pôde ser lido (não grava por cima).
    record: bool,
    played: Duration,
    last: Option<Instant>,
    saved: Duration,
    writer: Option<std::thread::JoinHandle<()>>,
}

impl PlayClock {
    fn new(g: &GameArgs) -> Self {
        let path = history_path(&history_dir(&g.save_dir), g.console, &g.rom);
        let (before, readable) = match History::load(&path) {
            Ok(h) => (h, true),
            Err(e) => {
                log::warn!("história de {}: {e}", g.rom.display());
                (History::default(), false)
            }
        };
        let record = readable && g.shot.is_none();
        PlayClock { path, before, record, played: Duration::ZERO, last: None, saved: Duration::ZERO, writer: None }
    }

    /// Um quadro do jogo rodou.
    fn tick(&mut self, now: Instant, today: impl FnOnce() -> Option<Date>) {
        if let Some(last) = self.last.replace(now) {
            // Um engasgo longo não vira tempo de jogo.
            self.played += (now - last).min(Duration::from_secs(1));
        }
        if self.record && self.played >= self.saved + HISTORY_EVERY {
            self.saved = self.played;
            self.write(today());
        }
    }

    /// O jogo parou (pergunta na tela): o tempo não corre.
    fn pause(&mut self) {
        self.last = None;
    }

    /// Grava numa thread: o cartão SD pode demorar, e o quadro não espera.
    fn write(&mut self, today: Option<Date>) {
        self.wait();
        let (h, path) = (self.before.with_play(self.played.as_secs(), today), self.path.clone());
        self.writer = Some(std::thread::spawn(move || {
            if let Err(e) = h.save(&path) {
                log::warn!("não deu para gravar {}: {e}", path.display());
            }
        }));
    }

    fn wait(&mut self) {
        if let Some(w) = self.writer.take() {
            let _ = w.join();
        }
    }

    /// O jogo fechou: grava o total e devolve os segundos jogados.
    fn finish(mut self, today: Option<Date>) -> u64 {
        let secs = self.played.as_secs();
        if self.record && secs >= retroplay_domain::history::MIN_PLAY_S {
            self.write(today);
        }
        self.wait();
        secs
    }
}

/// Tempo somado de cada parte do quadro: core, envio da imagem, desenho e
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
    /// Média de core + envio + desenho por quadro (ms): o que o quadro
    /// custa sem contar a espera do `present`.
    fn busy_ms(&self, n: u32) -> f64 {
        (self.run + self.upload + self.draw).as_secs_f64() * 1000.0 / n.max(1) as f64
    }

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

/// As linhas vivas da barra do "4:3 + console": embaixo, o FPS e as medidas
/// (se ligado).
/// `play`: a altura da linha "Nesta partida" e há quantos segundos se joga.
fn draw_panel_live(s: &mut Session, font: &mut Assets, stats: Option<&str>, play: Option<(f32, u64)>) {
    let (ow, oh) = s.output_size();
    let rect = game_rect(ow, oh, AspectMode::FourThreeConsole);
    let k = oh as f32 / 720.0;
    let x = rect.2 as f32 + (crate::menu::PANEL_X - 960.0) * k;
    // No fim da barra, alinhadas à direita: FPS, temperatura, CPU e RAM.
    let right = x + crate::menu::PANEL_W * k;
    if let Some((y, secs)) = play {
        let (text, px) = (stopwatch(secs), 16.0 * k);
        let tx = (right - 4.0 * k - font.measure(&text, px) - 4.0).round();
        font.draw_direct(&mut s.canvas, &text, px, tx, (y * k).round(), pal::LIGHT(), false);
    }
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

/// O painel de "4:3 + console" numa textura do tamanho da saída (só a barra
/// da direita é usada): em 1080p a etiqueta do cartucho, a logo e os textos
/// saem com 1,5× mais pixels de lado que em 720p.
/// `assets` fica de um desenho para o outro: a capa, a logo e os ícones já
/// carregados (e reduzidos) não voltam a sair do disco quando só a seção
/// do painel já carregados (e reduzidos) não voltam a sair do disco.
/// Devolve também a altura da linha "Nesta partida" (ver
/// `draw_console_panel`).
fn console_panel(
    s: &mut Session,
    g: &GameArgs,
    assets: &mut Option<Assets>,
    history: &History,
) -> Option<(sdl3::render::Texture, Option<f32>)> {
    if assets.is_none() {
        *assets = Assets::new().ok();
    }
    let assets = assets.as_mut()?;
    let k = crate::menu::panel_scale(s.output_size().1);
    let mut tex = scaled_target(&mut s.canvas, k).ok()?;
    let mut p = Painter::scaled(&mut s.canvas, assets, k);
    let live = crate::menu::draw_console_panel(&mut p, &g.media, g.console, &g.rom, s.cfg.zaparoo_mode, history);
    p.render(&mut tex).ok()?;
    Some((tex, live))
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
    let k = crate::menu::panel_scale(oh);
    let src = sdl3::render::FRect::new(960.0 * k, 0.0, 320.0 * k, 720.0 * k);
    let dst = sdl3::render::FRect::new(x, 0.0, ow as f32 - x, oh as f32);
    let _ = s.canvas.copy(tex, src, dst);
}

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

impl<T> SendBox<T> {
    /// Tira de dentro (numa closure `move`, pega a caixa inteira, que é
    /// `Send`, e não só o campo).
    fn into_inner(self) -> T {
        self.0
    }
}

type Loaded = (Vec<u8>, Core, Instant, Option<(Assets, sdl3::render::Texture)>);

/// Carrega o core numa thread e, até acabar, desenha a tela de entrada da
/// mídia (a mesma do menu, no tempo em que ela parou), para o cartucho e o
/// cartucho não travarem. `None` se o jogador fechou a janela no meio.
fn load_animated(s: &mut Session, g: &GameArgs, history: &History) -> Result<Option<Loaded>> {
    let started = Instant::now();
    if g.shot.is_some() {
        return load_core(g).map(|(d, c)| Some((d, c, started, None)));
    }
    let title = retroplay_domain::library::display_title(&g.rom);
    let sub = {
        let t = retroplay_domain::InfoTable::load(&g.media.join(g.console.dir_name()).join("infos"));
        crate::menu::insert_sub(t.get(&g.rom), g.console, &g.rom)
    };
    let art = retroplay_domain::media_art(&g.media, g.console, &g.rom);
    let line = history.headline();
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
                font.begin_frame(crate::paint::CACHE_BUDGET);
                let t = crate::menu::INSERT_S + started.elapsed().as_secs_f32();
                let mut p = Painter::new(&mut s.canvas, font);
                crate::menu::draw_insert_screen(
                    &mut p,
                    &g.media,
                    crate::sfx::Sfx::Insert,
                    t,
                    g.console,
                    &g.rom,
                    &art,
                    &title,
                    &sub,
                    (&line, ""),
                );
                if p.render(layer).is_ok() {
                    let _ = s.canvas.copy(&*layer, None, None);
                }
                s.canvas.present();
            }
            std::thread::sleep(Duration::from_millis(8));
        }
        h.join()
    });
    // Deu errado ou o jogador saiu: a camada e as imagens da tela de carga
    // não podem ficar na GPU (cada jogo que falhava deixava ~4 MB de CMA).
    let drop_gfx = |gfx: Option<(Assets, sdl3::render::Texture)>| {
        if let Some((mut a, t)) = gfx {
            a.free();
            crate::paint::free_texture(t);
        }
    };
    let loaded = match res {
        Ok(Ok(r)) => r.0,
        Ok(Err(e)) => {
            drop_gfx(gfx);
            return Err(e);
        }
        Err(_) => {
            drop_gfx(gfx);
            bail!("o carregamento do core caiu")
        }
    };
    if quit {
        drop_gfx(gfx);
        return Ok(None);
    }
    Ok(Some((loaded.0, loaded.1, started, gfx)))
}

/// Um pedido para a thread do core.
enum Job {
    /// Roda um quadro com estes controles; o `Vec` volta com o áudio dele
    /// (reaproveitado, sem alocar a cada quadro).
    Run([Joypad; MAX_PADS], Vec<i16>),
    /// R + SELECT por 3 s.
    Reset,
}

/// O que um `Run` devolve.
struct Ran {
    frame: Option<Frame>,
    audio: Vec<i16>,
    /// Tempo do `retro_run`.
    took: Duration,
}

/// A thread do core: roda os quadros pedidos e grava a bateria quando ela
/// muda (o disco também sai da thread do desenho). Acaba quando o jogo
/// fecha o canal, com a última gravação.
fn core_worker(core: &mut Core, jobs: Receiver<Job>, out: Sender<Ran>, save: &Path, mut saved: Option<Vec<u8>>, autosave: bool) {
    let mut frames = 0u32;
    while let Ok(job) = jobs.recv() {
        match job {
            Job::Reset => core.reset(),
            Job::Run(pads, mut audio) => {
                for (port, pad) in pads.iter().enumerate().take(MAX_PADS.min(MAX_PORTS)) {
                    for (bit, button) in BUTTON_BITS {
                        core.set_button(port, button, pad.0 & bit != 0);
                    }
                }
                let t = Instant::now();
                core.run();
                let took = t.elapsed();
                audio.clear();
                audio.extend_from_slice(core.audio());
                if out.send(Ran { frame: core.take_frame(), audio, took }).is_err() {
                    break;
                }
                frames += 1;
                if autosave && frames.is_multiple_of(SAVE_CHECK_FRAMES) {
                    flush_save(core, save, &mut saved);
                }
            }
        }
    }
    if autosave {
        flush_save(core, save, &mut saved);
    }
}

/// Acima disto (ms de core + envio + desenho por quadro, na média do
/// segundo) o jogo não cabe nos 16,7 ms de um quadro: o core passa a
/// calcular o próximo quadro enquanto este vai para a tela (Star Fox, Super
/// FX, leva ~13 ms de core no Pi a 1100 MHz e ficava em 52–54 fps). Custa
/// um quadro de atraso, então só liga quando precisa e desliga abaixo de
/// `PIPELINE_OFF_MS`.
const PIPELINE_ON_MS: f64 = 12.0;
const PIPELINE_OFF_MS: f64 = 9.0;

/// Roda o jogo até L+R+START+SELECT (ou fechar). A bateria/memory card vai
/// para o disco enquanto joga e na saída. Com o Zaparoo (`zap`), o cartão
/// também manda: tirou, 3 s depois pausa e pergunta; voltou, continua.
/// Devolve como acabou e quantos segundos foram jogados.
pub fn run_game(s: &mut Session, g: &GameArgs, mut zap: Option<&mut Zap>) -> Result<(GameEnd, u64)> {
    let mut clock = PlayClock::new(g);
    // O core carrega numa thread, e a tela de entrada do cartucho/CD segue
    // animada enquanto isso (ler a BIOS e o disco leva alguns segundos no Pi,
    // e a tela parava no meio do giro).
    let Some((rom_bytes, mut core, load_started, gfx)) = load_animated(s, g, &clock.before)? else {
        return Ok((GameEnd::Quit, 0));
    };
    // A fonte e a camada da tela de carga servem ao jogo inteiro (painel,
    // medidas, perguntas): uma fonte só e uma camada só. As imagens dela
    // (capa, cartucho) saem da GPU. Antes isto era descartado sem destruir
    // e cada jogo aberto deixava ~4 MB de CMA para trás.
    let (mut ui, mut prompt_layer) = match gfx {
        Some((mut a, mut layer)) => {
            a.free();
            layer.set_blend_mode(sdl3::render::BlendMode::Blend);
            (Some(a), Some(layer))
        }
        None => (None, None),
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
    let shooting = g.shot.is_some();
    let battery = has_battery(g.console, &rom_bytes);
    if !battery {
        log::info!("cartucho sem bateria: não há save para gravar");
    } else if let Ok(bytes) = std::fs::read(&save) {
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

    let mut video = Video::new(g.console.signal(), s.cfg.curve, s.cfg.scanlines);
    let fps = if av.fps > 1.0 { av.fps } else { 60.0 };
    let frame_time = Duration::from_secs_f64(1.0 / fps);
    let mut next = Instant::now();
    let mut frames = 0u32;
    let mut fps_t = Instant::now();
    let mut fps_n = 0u32;
    // Onde vai o tempo de cada quadro, somado no segundo (vai para o log).
    let mut prof = Prof::default();
    // FPS e temperatura no canto (opção).
    let show_stats = s.cfg.show_stats;
    let mut stats = if show_stats { stats_now(fps) } else { String::new() };
    // Cartão tirado há mais de 3 s: emulação parada com a pergunta na tela.
    let mut paused = false;
    let mut prev_a = true;
    // L+R+START+SELECT: a caixa "Sair do jogo?" com o jogo parado. O
    // atalho só abre de novo depois de solto.
    let mut prompt: Option<ExitPrompt> = None;
    let mut combo_held = true;
    // O que está na tela com o jogo parado (caixa de sair ou pergunta do
    // cartão), para não redesenhar o mesmo quadro 60 vezes por segundo.
    let mut shown: Option<u8> = None;
    // R + SELECT por 3 s: reinicia o jogo, com um aviso por um instante.
    let mut reset_hold = ResetHold::default();
    let mut reset_toast: Option<Instant> = None;
    // "4:3 + console": o painel da direita, desenhado uma vez.
    let console_layout = s.cfg.aspect == AspectMode::FourThreeConsole;
    let (panel, live_y) = match if console_layout { console_panel(s, g, &mut ui, &clock.before) } else { None } {
        Some((tex, live)) => (Some(tex), live),
        None => (None, None),
    };
    if let Some(a) = ui.as_mut() {
        // O painel já está na textura: a logo, a capa e o cartucho saem da GPU.
        a.free();
    }
    if (panel.is_some() || show_stats) && ui.is_none() {
        ui = Assets::new().ok();
    }
    let started = load_started;

    // O core roda na sua thread; esta só desenha. A ROM fica viva até o
    // fim (alguns cores leem direto dela).
    let _rom = rom_bytes;
    let worker_core = SendBox(&mut core);
    let save_for_worker = save.clone();
    let end = std::thread::scope(|sc| -> Result<GameEnd> {
        // Os canais nascem aqui dentro: em qualquer saída (até um erro no
        // meio), `job_tx` some antes do `scope` esperar a thread, e ela acaba.
        let (job_tx, job_rx) = channel::<Job>();
        let (ran_tx, ran_rx) = channel::<Ran>();
        let worker = std::thread::Builder::new()
            .name("core".into())
            .spawn_scoped(sc, move || {
                let core = worker_core.into_inner();
                core_worker(core, job_rx, ran_tx, &save_for_worker, saved, battery && !shooting);
            })
            .context("thread do core")?;
        // Um quadro pedido e ainda não recebido (só com `pipelined`).
        let mut in_flight = false;
        let mut pipelined = false;
        // Frame skip: atrasado (o quadro passou do seu tempo), o próximo roda
        // o core e toca o som mas não é desenhado, e o jogo segue na velocidade
        // certa. Nunca dois seguidos.
        let mut late = false;
        let mut skipped_last = false;
        let mut skipped = 0u32;
        // Quadro repetido: o core entregou a mesma imagem (jogo a 20 ou 30
        // fps, tela parada) e nada mudou por cima dela. A tela já mostra
        // isso: sem envio, desenho nem `present`, a GPU e a CPU descansam.
        // `redraw` força o desenho (algo fora da imagem mudou); uma vez por
        // segundo desenha de qualquer jeito, como no menu.
        let mut redraw = true;
        let mut repeated = 0u32;
        // A imagem de um quadro pulado: se o core disser em seguida "repete o
        // anterior" (quadro sem imagem), o anterior é esta, não a da tela.
        let mut dropped: Option<Frame> = None;
        // Os buffers de áudio vão e voltam da thread do core.
        let mut spare_audio: Vec<Vec<i16>> = Vec::new();
        // Recebe o quadro pedido (se houver) e já sobe a imagem: na pausa, a
        // tela mostra o último quadro do jogo.
        let settle = |in_flight: &mut bool, video: &mut Video, canvas: &mut sdl3::render::WindowCanvas, spare: &mut Vec<Vec<i16>>| {
            if std::mem::take(in_flight) {
                if let Ok(r) = ran_rx.recv() {
                    if let Some(f) = r.frame {
                        let _ = video.upload(canvas, f);
                    }
                    spare.push(r.audio);
                }
            }
        };
        // O ritmo: dorme até a hora do próximo quadro. Atrasado mais de meio
        // quadro, marca `late` e tenta alcançar; muito atrás (4 quadros), desiste e recomeça daqui.
        let pace = |next: &mut Instant, late: &mut bool| {
            *next += frame_time;
            let now = Instant::now();
            if *next > now {
                std::thread::sleep(*next - now);
                *late = false;
            } else {
                *late = now - *next > frame_time / 2;
                if now - *next > frame_time * 4 {
                    *next = now;
                }
            }
        };
        let end = 'game: loop {
            if s.poll().quit {
                break GameEnd::Quit;
            }
            let input = s.input();
            let combo = s.cfg.exit_combo_enabled() && is_exit_combo(input[0]);
            if combo && !combo_held && prompt.is_none() && !paused {
                log::info!("L+R+START+SELECT: pergunta se sai do jogo");
                prompt = Some(ExitPrompt::open(input[0]));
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
                clock.pause();
                settle(&mut in_flight, &mut video, &mut s.canvas, &mut spare_audio);
                // Jogo parado com a caixa: só desenha quando a escolha muda.
                if shown == Some(1 + pr.exit as u8) {
                    std::thread::sleep(frame_time);
                    continue;
                }
                shown = Some(1 + pr.exit as u8);
                let (ow, oh) = s.output_size();
                video.draw(&mut s.canvas, game_rect(ow, oh, s.cfg.aspect));
                draw_panel(s, panel.as_ref());
                draw_overlay(s, &mut ui, &mut prompt_layer, |p| crate::exit_modal::draw(p, pr.exit));
                s.canvas.present();
                std::thread::sleep(frame_time);
                continue;
            }
            if prompt.is_none() && !paused && reset_hold.update(input[0], started.elapsed().as_secs_f32()) {
                log::info!("R + SELECT por 3 s: reiniciando o jogo");
                let _ = job_tx.send(Job::Reset);
                reset_toast = Some(Instant::now());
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
                clock.pause();
                settle(&mut in_flight, &mut video, &mut s.canvas, &mut spare_audio);
                // A pergunta do cartão não muda: desenha uma vez e espera.
                if shown == Some(0) {
                    std::thread::sleep(frame_time);
                    continue;
                }
                shown = Some(0);
                let (ow, oh) = s.output_size();
                video.draw(&mut s.canvas, game_rect(ow, oh, s.cfg.aspect));
                draw_panel(s, panel.as_ref());
                draw_overlay(s, &mut ui, &mut prompt_layer, crate::exit_modal::draw_card_out);
                s.canvas.present();
                std::thread::sleep(frame_time);
                continue;
            }
            clock.tick(Instant::now(), || s.today());
            // Voltou da pausa: a caixa ainda está na tela.
            redraw |= shown.take().is_some();
            // Sem pipeline: pede o quadro e espera. Com pipeline: recebe o
            // quadro pedido na volta anterior e já pede o próximo, que o core
            // calcula enquanto este é desenhado.
            if !in_flight {
                let buf = spare_audio.pop().unwrap_or_default();
                if job_tx.send(Job::Run(input, buf)).is_err() {
                    bail!("a thread do core parou");
                }
            }
            let Ok(ran) = ran_rx.recv() else {
                bail!("a thread do core parou");
            };
            in_flight = false;
            if pipelined {
                let buf = spare_audio.pop().unwrap_or_default();
                in_flight = job_tx.send(Job::Run(input, buf)).is_ok();
            }
            if let Some(st) = &audio {
                let queued = st.queued_bytes().map(|b| b.max(0) as usize / 4).unwrap_or(0);
                if queued < audio_cap {
                    let _ = st.put_data_i16(&ran.audio);
                }
            }
            frames += 1;
            // Frame skip (ver `late`): o quadro rodou e tocou, mas não vai para a tela.
            let skip_draw = late && !skipped_last && !shooting;
            skipped_last = skip_draw;
            if skip_draw {
                skipped += 1;
                dropped = ran.frame.or(dropped.take());
                spare_audio.push(ran.audio);
                pace(&mut next, &mut late);
                continue;
            }
            let t1 = Instant::now();
            let mut changed = false;
            let dropped = dropped.take();
            if let Some(frame) = ran.frame.or(dropped) {
                match video.upload(&mut s.canvas, frame) {
                    Ok(c) => changed = c,
                    Err(e) => log::warn!("{e}"),
                }
            }
            let t2 = Instant::now();
            spare_audio.push(ran.audio);
            let forced = std::mem::take(&mut redraw);
            let repeat = !changed && !forced && reset_toast.is_none() && !shooting;

            if repeat {
                repeated += 1;
                prof.add(ran.took, t2 - t1, Duration::ZERO, Duration::ZERO);
            } else {
                let (ow, oh) = s.output_size();
                let rect = game_rect(ow, oh, s.cfg.aspect);
                video.draw(&mut s.canvas, rect);
                draw_panel(s, panel.as_ref());
                if let (true, Some(font)) = (panel.is_some(), ui.as_mut()) {
                    let st = show_stats.then_some(stats.as_str());
                    draw_panel_live(s, font, st, live_y.map(|y| (y, clock.played.as_secs())));
                } else if let (true, Some(font)) = (show_stats, ui.as_mut()) {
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
                if let Some(t) = reset_toast {
                    if t.elapsed() < Duration::from_millis(1800) {
                        draw_overlay(s, &mut ui, &mut prompt_layer, |p| crate::exit_modal::draw_toast(p, "Jogo reiniciado"));
                    } else {
                        reset_toast = None;
                    }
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
                prof.add(ran.took, t2 - t1, t3 - t2, t4 - t3);
            }

            fps_n += 1;
            if fps_t.elapsed() >= Duration::from_secs(1) {
                // Na captura o laço roda sem freio (centenas de quadros por
                // segundo): mostra o fps do jogo, o do core.
                let measured = if shooting { fps } else { fps_n as f64 / fps_t.elapsed().as_secs_f64() };
                // As medidas leem /sys e /proc: só quando aparecem na tela ou
                // vão para o log (a cada ~5 s).
                let log_now = frames % 300 < 60;
                if show_stats || log_now {
                    stats = stats_now(measured);
                }
                if log_now {
                    let mode = if pipelined { " · core em paralelo" } else { "" };
                    log::info!("{stats} · {}{mode} · {skipped} pulados · {repeated} repetidos", prof.text(fps_n));
                }
                skipped = 0;
                repeated = 0;
                redraw = true;
                // O jogo cabe no quadro? Senão, o core corre em paralelo.
                let busy = prof.busy_ms(fps_n);
                if !shooting && !pipelined && busy > PIPELINE_ON_MS {
                    log::info!("{busy:.1} ms por quadro: o core passa a rodar em paralelo com o desenho");
                    pipelined = true;
                } else if pipelined && busy < PIPELINE_OFF_MS {
                    log::info!("{busy:.1} ms por quadro: o core volta a rodar em sequência");
                    pipelined = false;
                }
                prof = Prof::default();
                fps_t = Instant::now();
                fps_n = 0;
            }

            if !shooting {
                pace(&mut next, &mut late);
            }
        };
        // Fecha o canal: a thread termina o que tem e grava a bateria.
        drop(job_tx);
        settle(&mut in_flight, &mut video, &mut s.canvas, &mut spare_audio);
        if worker.join().is_err() {
            log::error!("a thread do core caiu");
        }
        Ok(end)
    })?;


    // As texturas da GPU não se liberam sozinhas (`unsafe_textures`): sem
    // isto, cada jogo deixava dezenas de MB da CMA do Pi para trás.
    video.free();
    for t in [panel, prompt_layer].into_iter().flatten() {
        crate::paint::free_texture(t);
    }
    if let Some(a) = ui.as_mut() {
        a.free();
    }
    Ok((end, clock.finish(s.today())))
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
    fn play_clock_ignores_pauses_and_saves_the_total() {
        let root = std::env::temp_dir().join(format!("retroplay-clock-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let g = GameArgs {
            core: PathBuf::new(),
            rom: "/j/snes/Zelda (USA).sfc".into(),
            console: Console::Snes,
            system_dir: PathBuf::new(),
            save_dir: root.join("saves"),
            media: PathBuf::new(),
            shot: None,
            shot_seq: 0,
        };
        let today = Date { year: 2026, month: 5, day: 3 };
        let mut c = PlayClock::new(&g);
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        // 90 s jogando, 10 min numa pergunta, mais 30 s.
        for i in 0..=180 {
            c.tick(at(i * 500), || Some(today));
        }
        c.pause();
        for i in 0..=60 {
            c.tick(at(690_000 + i * 500), || Some(today));
        }
        assert_eq!(c.finish(Some(today)), 120);
        let h = History::load(&root.join("saves/history/snes/Zelda (USA).txt")).unwrap();
        assert_eq!((h.seconds, h.plays, h.first), (120, 1, Some(today)));
        let _ = std::fs::remove_dir_all(&root);
    }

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
