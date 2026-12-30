//! O SixteeN Pi ligado: boot → lista → cartucho entrando → jogo →
//! L+R+START+SELECT → de volta à lista. As telas vão retas, sem efeito.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::Result;
use retroplay_domain::{scan, Config, Console, Joypad, Slots};

use crate::game_menu::{About, GameMenu};
use crate::menu::{Action, Kb, Menu, Screen};
use crate::netctl::{self, Done, Job};
use crate::paint::{ui_target, Assets, Painter, Scene};
use crate::player::{run_game, GameArgs, GameEnd};
use crate::session::Session;
use crate::zap::{socket_path, Zap};
use retroplay_domain::SlotAction;

/// Onde fica cada coisa. No Pi: `~/retroplay/cores` e a pasta da rede `~/dados/{roms,saves,assets,bios}`.
pub struct Paths {
    pub jogos: PathBuf,
    pub cores: PathBuf,
    pub saves: PathBuf,
    /// Estados salvos e screenshots, na pasta da rede.
    pub states: PathBuf,
    pub shots: PathBuf,
    pub media: PathBuf,
    /// BIOS dos cores que pedem (pasta `bios/`).
    pub system: PathBuf,
    /// `retroplay.cfg`, regravado quando as opções mudam.
    pub cfg: PathBuf,
}

/// Captura de teste de uma tela, sem janela.
pub struct UiShot {
    pub screen: String,
    pub out: PathBuf,
    /// Segundos dentro da tela (animações).
    pub at: f32,
}

fn core_path(cores: &Path, console: Console) -> PathBuf {
    let ext = if cfg!(target_os = "macos") { "dylib" } else { "so" };
    cores.join(format!("{}_libretro.{ext}", console.core()))
}

pub fn run(cfg: Config, fullscreen: bool, from_splash: bool, paths: Paths, shot: Option<UiShot>) -> Result<()> {
    let mut s = Session::new(cfg, fullscreen, shot.is_some())?;
    let mut assets = Assets::new()?;
    let mut target = ui_target(&mut s.canvas)?;
    if shot.is_none() {
        refresh_splash(&mut s, &mut assets, &mut target, &paths);
    }
    // O banco de infos dos jogos (fixo no binário) é lido numa thread,
    // enquanto o boot anima.
    std::thread::spawn(|| {
        retroplay_domain::infodb::table(Console::Snes);
    });
    // A biblioteca é lida numa thread: o primeiro quadro do boot sai logo
    // (ler a pasta de jogos, no cartão ou na rede, deixava a tela preta e
    // parada por alguns segundos). Nas capturas (`shot`), lê na hora.
    let mut scan_rx = None;
    let mut rescan_rx: Option<std::sync::mpsc::Receiver<retroplay_domain::Library>> = None;
    let lib = if shot.is_none() {
        let (tx, rx) = std::sync::mpsc::channel();
        let dir = paths.jogos.clone();
        std::thread::spawn(move || {
            let _ = tx.send(scan(&dir));
        });
        scan_rx = Some(rx);
        retroplay_domain::Library::default()
    } else {
        let lib = scan(&paths.jogos);
        log::info!("{} jogos em {}", lib.games.len(), paths.jogos.display());
        lib
    };

    let start = Instant::now();
    let clock = |start: Instant| start.elapsed().as_secs_f32();
    let mut menu = Menu::new(lib, &paths.media, 0.0);
    menu.cfg = s.cfg.clone();
    menu.panel_scale = crate::menu::panel_scale(s.output_size().1);
    menu.history_dir = Some(retroplay_domain::history::history_dir(&paths.saves));
    menu.shots_dir = Some(paths.shots.clone());
    menu.today = s.today();
    menu.address = local_address();
    if from_splash {
        // O splash já mostrou o logo: pula a linha da TV abrindo.
        menu.skip_power_on();
    }
    if shot.is_none() && cfg!(target_os = "linux") && !s.cfg.network {
        // A rede ficou desligada nas opções: mantém desligada ao ligar.
        set_network(false);
    }

    if let Some(shot) = &shot {
        if shot.screen == "scroll" {
            return scroll_bench(&mut s, &mut assets, &mut target, &mut menu, &shot.out);
        }
        let now = 1000.0;
        if shot.screen == "panel" {
            // A barra do "4:3 + console" (como no jogo), com medidas de exemplo.
            let console = Console::Snes;
            let game = menu.lib.games.first().map(|g| g.path.clone()).unwrap_or_default();
            let k = menu.panel_scale;
            let mut target = crate::paint::scaled_target(&mut s.canvas, k)?;
            let mut p = Painter::scaled(&mut s.canvas, &mut assets, k);
            p.grad(0.0, 0.0, 1280.0, 720.0, crate::paint::pal::BG_TOP(), crate::paint::pal::BG_BOTTOM());
            let path = retroplay_domain::history::history_path(&retroplay_domain::history::history_dir(&paths.saves), console, &game);
            let h = retroplay_domain::History::load(&path).unwrap_or_default();
            let live = crate::menu::draw_console_panel(&mut p, &paths.media, console, &game, s.cfg.zaparoo_mode, &h);
            let x = crate::menu::PANEL_X;
            let right = x + crate::menu::PANEL_W;
            if let Some(y) = live {
                p.text("12:40", 16.0, right - 4.0, y, crate::paint::pal::LIGHT(), crate::paint::Align::Right);
            }
            let mut y = crate::menu::PANEL_STATS_Y;
            for line in ["60 fps · 52 °C", "1100 MHz · 612 MB livres"] {
                p.text(line, 16.0, right, y, crate::paint::pal::DARK(), crate::paint::Align::Right);
                y += 19.0;
            }
            p.render(&mut target)?;
            s.canvas.set_draw_color(sdl3::pixels::Color::RGB(0, 0, 0));
            s.canvas.clear();
            let _ = s.canvas.copy(&target, None, None);
            return crate::shot::save(&s.canvas, &shot.out);
        }
        // Os menus de dentro do jogo, sobre um fundo liso.
        let over = match shot.screen.as_str() {
            "exit" => Some((GameMenu::exit(), &[][..])),
            "cardout" => Some((GameMenu::card_out(), &[][..])),
            "gamemenu" => Some((GameMenu::options(), &[][..])),
            "savestate" => Some((GameMenu::options(), &[Joypad::DOWN, Joypad::A][..])),
            "loadstate" => Some((GameMenu::options(), &[Joypad::DOWN, Joypad::DOWN, Joypad::A][..])),
            "takeshot" => Some((GameMenu::options(), &[Joypad::DOWN, Joypad::DOWN, Joypad::DOWN, Joypad::A][..])),
            _ => None,
        };
        if let Some((mut over, keys)) = over {
            let game = menu.lib.games.first().map(|g| g.path.clone()).unwrap_or_default();
            let about = About {
                title: retroplay_domain::library::display_title(&game),
                states: Slots::states(&paths.states, &game),
                shots: Slots::shots(&paths.shots, &game),
                manual: retroplay_domain::manual::find_manual(&paths.media, Console::Snes, &game),
            };
            for k in keys {
                over.update(&about, Joypad(*k));
            }
            for i in 0..60 {
                let mut p = Painter::new(&mut s.canvas, &mut assets);
                p.grad(0.0, 0.0, 1280.0, 720.0, crate::paint::pal::SOFT(), crate::paint::pal::DARK());
                over.draw(&mut p, &about);
                p.render(&mut target)?;
                if i > 0 && !assets.loading() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            let _ = s.canvas.copy(&target, None, None);
            return crate::shot::save(&s.canvas, &shot.out);
        }
        let screen = match shot.screen.as_str() {
            "boot" => Screen::Boot,
            "about" => Screen::About { back: Box::new(Screen::Games) },
            // A reindexação: lendo a pasta, com as capas andando e pronta.
            "reindex-scan" => Screen::Reindex,
            "reindex" => {
                menu.reindex.found = Some((213, 5, 1));
                crate::thumbs::show_progress(Some((318, 852)));
                Screen::Reindex
            }
            "reindex-done" => {
                menu.reindex.found = Some((213, 5, 1));
                Screen::Reindex
            }
            "tech" => {
                menu.tech = crate::sysinfo::collect(&crate::sysinfo::Live {
                    renderer: &s.canvas.renderer_name,
                    video_driver: "kmsdrm",
                    output: s.output_size(),
                    address: menu.address.as_deref(),
                    wifi: Some("Casa"),
                    zaparoo_online: true,
                    games: menu.lib.games.len(),
                    dados: paths.jogos.parent().unwrap_or(&paths.jogos),
                    update: menu.update_text(),
                });
                Screen::TechInfo { back: Box::new(Screen::Games) }
            }
            "insertcard" => {
                menu.zaparoo_online = true;
                Screen::InsertCard { back: None }
            }
            "reading" => {
                menu.card_reading(now - shot.at.min(0.5));
                Screen::InsertCard { back: None }
            }
            "firstboot" => Screen::FirstBoot,
            "manual" => {
                // Só para conferir o desenho (setas, contagem): páginas de mentira.
                let pages = (1..=3).map(|n| std::path::PathBuf::from(format!("/nada/{n:03}.jpg"))).collect();
                Screen::Manual { title: "Super Mario World".into(), pages, page: 0 }
            }
            "games" | "backcover" => Screen::Games,
            "options" => {
                menu.wifi_scanned(netctl::sample());
                Screen::Options { back: Box::new(Screen::Games) }
            }
            "wifi" | "keyboard" => {
                menu.wifi_scanned(netctl::sample());
                let opts = Box::new(Screen::Options { back: Box::new(Screen::Games) });
                if shot.screen == "wifi" {
                    Screen::Wifi { back: opts }
                } else {
                    Screen::Keyboard { kb: Kb::WifiPsk("Casa 5G".into()), back: opts }
                }
            }
            _ => {
                let console = Console::Snes;
                let game = menu.lib.games.first().cloned();
                match game {
                    Some(g) if shot.screen == "history" => Screen::History { console, game: g.path, title: g.title },
                    Some(g) if shot.screen == "shots" => {
                        let slots = Slots::shots(&paths.shots, &g.path);
                        let view = crate::views::Shots::new(slots, &g.title, false);
                        Screen::Shots { view, back: Box::new(Screen::Games) }
                    }
                    Some(g) if shot.screen == "eject" => {
                        menu.eject(console, g.path, 2520, Screen::Games, now);
                        menu.screen.clone()
                    }
                    Some(g) => Screen::Insert { console, game: g.path, title: g.title },
                    None => Screen::Boot,
                }
            }
        };
        menu.go(screen, now - shot.at);
        menu.clock = s.clock();
        // Os valores de exemplo do cabeçalho.
        let example_pads = 1;
        menu.address = Some("192.168.0.42".into());
        menu.wifi_scanned(netctl::sample());
        // As capas abrem numa thread: a captura espera elas (até ~3 s). A
        // contracapa é pedida com a capa já na tela, como no uso (X).
        let flips = if shot.screen == "backcover" { 1 } else { 0 };
        for flip in 0..=flips {
            if flip == 1 {
                menu.flip_cover();
            }
            for i in 0..60 {
                draw(&mut s, &mut assets, &mut target, &menu, now, example_pads, &mut None)?;
                if i > 0 && !assets.loading() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        }
        return crate::shot::save(&s.canvas, &shot.out);
    }

    // Wi-Fi e SSH respondem por aqui, sem travar a tela.
    let (net_tx, net_rx) = std::sync::mpsc::channel::<Done>();
    // Zaparoo: cartões (API do Core) e o `retroplay-ctl` (launcher). Sempre
    // ligado; o modo Zaparoo só esconde as listas.
    let mut zap = Zap::start(&socket_path());
    let mut tech_at: Option<f32> = None;
    // Atualização: procura uma vez ao ligar (com rede e endereço).
    if s.cfg.network {
        if let Some(url) = s.cfg.update_url.clone() {
            menu.update = crate::menu::UpdState::Checking;
            netctl::spawn(Job::UpdateCheck { url }, net_tx.clone());
        }
    }
    let frame = Duration::from_secs_f64(1.0 / 60.0);
    let mut next = Instant::now();
    // O último quadro na tela: igual, não desenha de novo. Uma vez por
    // segundo redesenha de qualquer jeito (rede de segurança para algo que
    // tenha mexido na tela por fora).
    let mut scene: Option<Scene> = None;
    let mut forced = Instant::now();
    let mut foley = crate::sfx::Foley::default();
    loop {
        if s.poll().quit {
            return Ok(());
        }
        while let Ok(done) = net_rx.try_recv() {
            match done {
                Done::Scan(nets) => menu.wifi_scanned(nets),
                Done::Connect(r) => {
                    let ok = r.is_ok();
                    menu.wifi_connected(r);
                    if ok {
                        menu.address = local_address();
                        menu.wifi.scanning = true;
                        netctl::spawn(Job::Scan { fresh: false }, net_tx.clone());
                    }
                }
                Done::Ssh(r) => {
                    if let Err(e) = r {
                        log::warn!("ssh: {e}");
                        menu.note = Some("Não deu para mudar o SSH.".into());
                    }
                }
                Done::UpdateCheck(r) => {
                    menu.update = match r {
                        Ok(m) if m.is_newer_than(&crate::updater::current()) => {
                            log::info!("atualização disponível: v{}", m.version);
                            crate::menu::UpdState::Available(m)
                        }
                        Ok(_) => crate::menu::UpdState::UpToDate,
                        Err(e) => {
                            log::warn!("atualização: {e}");
                            crate::menu::UpdState::Failed(e)
                        }
                    };
                }
                Done::UpdateInstall(r) => match r {
                    Ok(v) => {
                        log::info!("atualizado para v{v}: reiniciando");
                        menu.update = crate::menu::UpdState::Installed(v.to_string());
                        crate::updater::restart();
                    }
                    Err(e) => {
                        log::warn!("atualização: {e}");
                        menu.update = crate::menu::UpdState::Failed(e);
                    }
                },
                Done::SshPassword(r) => {
                    menu.note = Some(match r {
                        Ok(()) => "Senha do SSH trocada.".into(),
                        Err(e) => {
                            log::warn!("senha do ssh: {e}");
                            "Não deu para trocar a senha do SSH.".into()
                        }
                    });
                }
            }
        }
        let (pressed, held) = s.menu_input();
        let now = clock(start);
        // A biblioteca chegou? No fim do boot espera por ela, para a tela
        // seguinte já abrir com os jogos.
        if let Some(rx) = &scan_rx {
            let got = if menu.boot_finishing(now) { rx.recv().ok() } else { rx.try_recv().ok() };
            if let Some(lib) = got {
                log::info!("{} jogos em {}", lib.games.len(), paths.jogos.display());
                menu.set_library(lib);
                menu.warm_art(crate::thumbs::WARM_WORKERS);
                scan_rx = None;
            }
        }
        if let Some(lib) = rescan_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            log::info!("reindexado: {} jogos", lib.games.len());
            menu.reindexed(lib);
            rescan_rx = None;
        }
        for act in zap.poll() {
            match act {
                SlotAction::ShowInserting => menu.card_reading(now),
                SlotAction::Boot { console, game } => menu.card_boot(console, game, now),
                SlotAction::Unrecognized => menu.card_unknown(now),
                _ => {}
            }
        }
        menu.zaparoo_online = zap.online;
        // Informações técnicas: recolhe ao entrar e a cada 2 s.
        if matches!(menu.screen, Screen::TechInfo { .. }) {
            if tech_at.is_none_or(|t| now - t >= 2.0) {
                let video_driver = s.video_driver();
                menu.tech = crate::sysinfo::collect(&crate::sysinfo::Live {
                    renderer: &s.canvas.renderer_name,
                    video_driver: &video_driver,
                    output: s.output_size(),
                    address: menu.address.as_deref(),
                    wifi: menu.wifi.current(),
                    zaparoo_online: zap.online,
                    games: menu.lib.games.len(),
                    dados: paths.jogos.parent().unwrap_or(&paths.jogos),
                    update: menu.update_text(),
                });
                tech_at = Some(now);
            }
        } else {
            tech_at = None;
        }
        let mut launch = None;
        match menu.update(pressed, held, now) {
            Some(Action::Launch { console, game }) => launch = Some((console, game)),
            Some(Action::Config(cfg)) => {
                s.cfg = cfg;
                save_cfg(&s.cfg, &paths.cfg);
            }
            Some(Action::Network(on)) => {
                s.cfg.network = on;
                save_cfg(&s.cfg, &paths.cfg);
                set_network(on);
                menu.address = if on { local_address() } else { None };
            }
            Some(Action::Rescan) => {
                // Numa thread: a tela de reindexar anima enquanto a pasta
                // (no cartão ou na rede) é lida.
                let (tx, rx) = std::sync::mpsc::channel();
                let dir = paths.jogos.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(scan(&dir));
                });
                rescan_rx = Some(rx);
            }
            Some(Action::WifiScan { fresh }) => netctl::spawn(Job::Scan { fresh }, net_tx.clone()),
            Some(Action::WifiConnect { ssid, psk }) => netctl::spawn(Job::Connect { ssid, psk }, net_tx.clone()),
            Some(Action::Ssh(on)) => {
                s.cfg.ssh = on;
                save_cfg(&s.cfg, &paths.cfg);
                netctl::spawn(Job::Ssh(on), net_tx.clone());
            }
            Some(Action::SshPassword(pw)) => netctl::spawn(Job::SshPassword(pw), net_tx.clone()),
            Some(Action::UpdateCheck) => {
                if let Some(url) = s.cfg.update_url.clone() {
                    netctl::spawn(Job::UpdateCheck { url }, net_tx.clone());
                }
            }
            Some(Action::UpdateInstall(m)) => netctl::spawn(Job::UpdateInstall(m), net_tx.clone()),
            Some(Action::PowerOff) => {
                power_off();
                return Ok(());
            }
            None => {}
        }
        if let Some((console, game)) = launch {
            let g = GameArgs {
                core: core_path(&paths.cores, console),
                rom: game,
                console,
                system_dir: paths.system.clone(),
                save_dir: paths.saves.clone(),
                states_dir: paths.states.clone(),
                shots_dir: paths.shots.clone(),
                media: paths.media.clone(),
                shot: None,
                shot_seq: 0,
            };
            let now = clock(start);
            crate::thumbs::pause(true);
            // Fecha a saída de som do cartucho: a do jogo abre em seguida.
            foley.update(&s.audio_sys, None);
            let (end, played) = match run_game(&mut s, &g, Some(&mut zap)) {
                Ok((end, played)) => (Ok(end), played),
                Err(e) => (Err(e), 0),
            };
            let now_end = clock(start);
            crate::thumbs::pause(false);
            // O Core precisa saber que o jogo fechou, senão ignora o mesmo
            // cartão de novo. `Next` já é o Core ligando outro jogo.
            if !matches!(end, Ok(GameEnd::Quit | GameEnd::Next { .. })) {
                crate::zap::tell_core_stopped();
            }
            match end {
                Ok(GameEnd::Quit) => return Ok(()),
                // O cartucho sai do console, e então a lista (ou "insira").
                Ok(GameEnd::Back) => {
                    zap.game_closed();
                    let next = menu.screen.clone();
                    menu.eject(console, g.rom, played, next, now_end);
                }
                Ok(GameEnd::Eject) => {
                    let home = menu.home();
                    menu.eject(console, g.rom, played, home, now_end);
                }
                Ok(GameEnd::Swap) => menu.card_reading(now),
                Ok(GameEnd::Next { console, game }) => menu.card_boot(console, game, now),
                Err(e) => {
                    log::error!("o jogo não ligou: {e:#}");
                    zap.game_closed();
                }
            }
            // O A/START que ligou o jogo, ou o atalho de saída, não contam
            // como aperto novo na lista.
            s.reset_menu_input();
            next = Instant::now();
            // A tela tem o último quadro do jogo: o menu desenha tudo de novo.
            scene = None;
            continue;
        }
        menu.clock = s.clock();
        foley.update(&s.audio_sys, menu.sound_cue(now));
        if forced.elapsed() >= Duration::from_secs(1) {
            menu.today = s.today();
            let had = menu.address.is_some();
            menu.address = if s.cfg.network { local_address() } else { None };
            if menu.address.is_some() && !had && !menu.wifi.scanning {
                // O Wi-Fi entrou depois do app: o sinal da rede.
                menu.wifi.scanning = true;
                netctl::spawn(Job::Scan { fresh: false }, net_tx.clone());
            }
            scene = None;
            forced = Instant::now();
        }
        let pads = s.connected_pads();
        if draw(&mut s, &mut assets, &mut target, &menu, now, pads, &mut scene)? {
            s.canvas.present();
        }

        next += frame;
        let t = Instant::now();
        if next > t {
            std::thread::sleep(next - t);
        } else {
            next = t;
        }
    }
}

/// Regrava `splash.bmp` (ao lado da config) com o boot atual: é a
/// imagem que o Pi mostra no começo do boot, antes do app abrir.
fn save_splash(s: &mut Session, assets: &mut Assets, target: &mut sdl3::render::Texture, paths: &Paths) {
    let Some(dir) = paths.cfg.parent() else {
        return;
    };
    let mut boot = Menu::new(retroplay_domain::Library::default(), &paths.media, 0.0);
    boot.cfg = s.cfg.clone();
    let r = draw(s, assets, target, &boot, 0.4, 0, &mut None).and_then(|_| crate::shot::save(&s.canvas, &dir.join("splash.bmp")));
    if let Err(e) = r {
        log::warn!("splash: {e:#}");
    }
}

/// A atualização pela rede troca só o binário: o `splash.bmp` do Pi ficaria
/// com a tela de boot da versão antiga (a logo antiga, por exemplo). Na primeira vez que uma versão nova abre, regrava
/// o splash e anota a versão em `splash.ver`. Só onde já existe um
/// `splash.bmp` (no Pi), para não criar um no Mac.
fn refresh_splash(s: &mut Session, assets: &mut Assets, target: &mut sdl3::render::Texture, paths: &Paths) {
    let Some(dir) = paths.cfg.parent() else {
        return;
    };
    if !dir.join("splash.bmp").exists() {
        return;
    }
    let ver_path = dir.join("splash.ver");
    let current = env!("CARGO_PKG_VERSION");
    if std::fs::read_to_string(&ver_path).is_ok_and(|v| v.trim() == current) {
        return;
    }
    save_splash(s, assets, target, paths);
    if let Err(e) = std::fs::write(&ver_path, current) {
        log::warn!("splash.ver: {e}");
    }
}

/// Grava a config (temporário + renomear: a energia pode cair).
fn save_cfg(cfg: &Config, path: &Path) {
    let tmp = path.with_extension("tmp");
    let r = path
        .parent()
        .map(std::fs::create_dir_all)
        .unwrap_or(Ok(()))
        .and_then(|_| std::fs::write(&tmp, cfg.to_string()))
        .and_then(|_| std::fs::rename(&tmp, path));
    match r {
        Ok(()) => log::info!("config gravada em {}", path.display()),
        Err(e) => log::warn!("não deu para gravar {}: {e}", path.display()),
    }
}

/// O IP desta máquina na rede local (sem mandar nada: o UDP "conectado" só
/// escolhe a rota).
fn local_address() -> Option<String> {
    let sock = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.connect("192.0.2.1:9").ok()?;
    let ip = sock.local_addr().ok()?.ip();
    (!ip.is_unspecified()).then(|| ip.to_string())
}

/// Liga/desliga Wi-Fi, pasta de jogos e SSH pelo `retroplay-net` (instalado
/// pelo `setup.sh`, liberado no sudoers). Fora do Pi só registra.
fn set_network(on: bool) {
    let arg = if on { "on" } else { "off" };
    if !cfg!(target_os = "linux") {
        log::info!("rede {arg} (só no Pi)");
        return;
    }
    match std::process::Command::new("sudo").args(["-n", "/usr/local/bin/retroplay-net", arg]).spawn() {
        Ok(_) => log::info!("rede {arg}"),
        Err(e) => log::warn!("retroplay-net {arg}: {e}"),
    }
}

/// Desliga o Pi. Fora do Pi, só fecha o app.
fn power_off() {
    if !cfg!(target_os = "linux") {
        log::info!("desligar (só no Pi): fechando o app");
        return;
    }
    if let Err(e) = std::process::Command::new("sudo").args(["-n", "/usr/bin/systemctl", "poweroff"]).spawn() {
        log::warn!("desligar: {e}");
    }
}

fn draw(
    s: &mut Session,
    assets: &mut Assets,
    target: &mut sdl3::render::Texture,
    menu: &Menu,
    now: f32,
    pads: usize,
    scene: &mut Option<Scene>,
) -> Result<bool> {
    assets.begin_frame(crate::paint::CACHE_BUDGET);
    let mut p = Painter::new(&mut s.canvas, assets);
    menu.draw(&mut p, now, pads);
    // Quadro igual ao que já está na tela: nada a fazer (`scene` vazio
    // sempre desenha).
    if !p.render_changed(target, scene)? {
        return Ok(false);
    }
    s.canvas.set_draw_color(sdl3::pixels::Color::RGB(0, 0, 0));
    s.canvas.clear();
    // Reta, a tela toda: sem tubo nem scanlines.
    let _ = s.canvas.copy(target, None, None);
    Ok(true)
}

/// `retroplay shot scroll <relatório.txt>`: mede a rolagem da lista como a
/// pessoa faz, segurando baixo do primeiro ao último jogo a 60 quadros por
/// segundo, e depois tocando baixo jogo a jogo. Grava os quadros lentos
/// (acima de 20 ms) com onde o tempo foi: `update`, montar a tela (que
/// sobe texturas, abre imagens e rasteriza textos) e desenhar.
fn scroll_bench(
    s: &mut Session,
    assets: &mut Assets,
    target: &mut sdl3::render::Texture,
    menu: &mut Menu,
    out: &Path,
) -> Result<()> {
    use crate::paint::stats;
    menu.go(Screen::Games, 0.0);
    let len = menu.lib.games.len();
    let frame = Duration::from_secs_f64(1.0 / 60.0);
    let started = Instant::now();
    let mut next = Instant::now();
    let mut scene = None;
    let mut report = String::new();
    let mut times = Vec::new();
    let mut i = 0usize;
    // Segurando: ~ a lista toda; depois 40 toques, um a cada 12 quadros.
    let hold_frames = 60 + len * 8;
    let total = hold_frames + 40 * 12 + 60;
    while i < total {
        let now = started.elapsed().as_secs_f32();
        let (pressed, held) = if i < 30 {
            (Joypad(0), Joypad(0))
        } else if i < hold_frames {
            (Joypad(if i == 30 { Joypad::DOWN } else { 0 }), Joypad(Joypad::DOWN))
        } else if (i - hold_frames).is_multiple_of(12) && i < hold_frames + 40 * 12 {
            // Do fim para cima, um toque a cada 12 quadros.
            (Joypad(Joypad::UP), Joypad(Joypad::UP))
        } else {
            (Joypad(0), Joypad(0))
        };
        let t0 = Instant::now();
        let _ = menu.update(pressed, held, now);
        let t1 = Instant::now();
        assets.begin_frame(crate::paint::CACHE_BUDGET);
        let mut p = Painter::new(&mut s.canvas, assets);
        menu.draw(&mut p, now, 1);
        let t2 = Instant::now();
        let changed = p.render_changed(target, &mut scene)?;
        if changed {
            s.canvas.set_draw_color(sdl3::pixels::Color::RGB(0, 0, 0));
            s.canvas.clear();
            let _ = s.canvas.copy(&*target, None, None);
            s.canvas.present();
        }
        let t3 = Instant::now();
        let ms = |a: Instant, b: Instant| (b - a).as_secs_f32() * 1000.0;
        let total_ms = ms(t0, t3);
        let [up, sync, text] = stats::take();
        times.push(total_ms);
        if total_ms > 20.0 {
            let sel = menu.selected_index();
            report.push_str(&format!(
                "quadro {i:4} jogo {sel:3}: {total_ms:6.1} ms = update {:5.1} + montar {:5.1} (texturas {}x {:.1} ms, abertas na hora {}x {:.1} ms, textos {}x {:.1} ms) + desenhar {:5.1}\n",
                ms(t0, t1),
                ms(t1, t2),
                up.0,
                up.1,
                sync.0,
                sync.1,
                text.0,
                text.1,
                ms(t2, t3),
            ));
        }
        i += 1;
        next += frame;
        let t = Instant::now();
        if next > t {
            std::thread::sleep(next - t);
        } else {
            next = t;
        }
    }
    let slow = times.iter().filter(|t| **t > 20.0).count();
    let mut sorted = times.clone();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let pct = |q: f32| sorted[((sorted.len() - 1) as f32 * q) as usize];
    let head = format!(
        "{} jogos, {} quadros: mediana {:.1} ms, p95 {:.1} ms, pior {:.1} ms, {} acima de 20 ms\n",
        len,
        times.len(),
        pct(0.5),
        pct(0.95),
        pct(1.0),
        slow
    );
    print!("{head}");
    std::fs::write(out, head + &report)?;
    Ok(())
}
