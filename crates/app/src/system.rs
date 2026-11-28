//! O RetroPlay_OS ligado: boot → console → lista → mídia entrando → jogo →
//! L+R+START+SELECT → de volta à lista. Telas passam pelo mesmo tubo do
//! jogo.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::Result;
use retroplay_domain::crt::CRT_WARP;
use retroplay_domain::{scan, Config, Console};

use crate::menu::{Action, Kb, Menu, Screen};
use crate::netctl::{self, Done, Job};
use crate::paint::{ui_target, Assets, Painter};
use crate::player::{run_game, GameArgs, GameEnd};
use crate::session::Session;
use crate::video::Tube;

/// Onde fica cada coisa. No Pi: `~/retroplay/cores` e a pasta da rede `~/dados/{roms,saves,assets,bios}`.
pub struct Paths {
    pub jogos: PathBuf,
    pub cores: PathBuf,
    pub saves: PathBuf,
    pub media: PathBuf,
    /// BIOS do PSX.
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
    /// Para `insert`: qual console.
    pub console: Option<Console>,
}

fn core_path(cores: &Path, console: Console) -> PathBuf {
    let ext = if cfg!(target_os = "macos") { "dylib" } else { "so" };
    cores.join(format!("{}_libretro.{ext}", console.core()))
}

pub fn run(cfg: Config, fullscreen: bool, from_splash: bool, paths: Paths, shot: Option<UiShot>) -> Result<()> {
    let mut s = Session::new(cfg, fullscreen, shot.is_some())?;
    let mut assets = Assets::new()?;
    let mut target = ui_target(&mut s.canvas)?;
    let mut tube = Tube::new(if s.cfg.curve { CRT_WARP } else { 0.0 });
    let lib = scan(&paths.jogos);
    log::info!("{} jogos em {}", lib.total(), paths.jogos.display());

    let start = Instant::now();
    let clock = |start: Instant| start.elapsed().as_secs_f32();
    let mut menu = Menu::new(lib, &paths.media, 0.0);
    menu.cfg = s.cfg.clone();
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
        let now = 1000.0;
        let screen = match shot.screen.as_str() {
            "boot" => Screen::Boot,
            "firstboot" => Screen::FirstBoot,
            "consoles" => Screen::Consoles,
            "games" => Screen::Games,
            "options" => {
                menu.wifi_scanned(netctl::sample());
                Screen::Options { back: Box::new(Screen::Consoles) }
            }
            "wifi" | "keyboard" => {
                menu.wifi_scanned(netctl::sample());
                let opts = Box::new(Screen::Options { back: Box::new(Screen::Consoles) });
                if shot.screen == "wifi" {
                    Screen::Wifi { back: opts }
                } else {
                    Screen::Keyboard { kb: Kb::WifiPsk("Casa 5G".into()), back: opts }
                }
            }
            _ => {
                let console = shot.console.unwrap_or(Console::Snes);
                let pos = menu.lib.consoles.iter().position(|(c, _)| *c == console);
                let game = pos.and_then(|i| menu.lib.consoles[i].1.first().cloned());
                match game {
                    Some(g) => Screen::Insert { console, game: g.path, title: g.title },
                    None => Screen::Boot,
                }
            }
        };
        if shot.screen == "games" || shot.screen == "insert" {
            if let Some(c) = shot.console {
                menu.select_console(c);
            }
        }
        menu.go(screen, now - shot.at);
        draw(&mut s, &mut assets, &mut target, &mut tube, &menu, now)?;
        return crate::shot::save(&s.canvas, &shot.out);
    }

    // Wi-Fi e SSH respondem por aqui, sem travar a tela.
    let (net_tx, net_rx) = std::sync::mpsc::channel::<Done>();
    let frame = Duration::from_secs_f64(1.0 / 60.0);
    let mut next = Instant::now();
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
        let mut launch = None;
        match menu.update(pressed, held, now) {
            Some(Action::Launch { console, game }) => launch = Some((console, game)),
            Some(Action::Config(cfg)) => {
                s.cfg = cfg;
                save_cfg(&s.cfg, &paths.cfg);
                tube.set_warp(if s.cfg.curve { CRT_WARP } else { 0.0 });
            }
            Some(Action::Network(on)) => {
                s.cfg.network = on;
                save_cfg(&s.cfg, &paths.cfg);
                set_network(on);
                menu.address = if on { local_address() } else { None };
            }
            Some(Action::Rescan) => {
                let lib = scan(&paths.jogos);
                log::info!("reindexado: {} jogos", lib.total());
                menu.set_library(lib);
            }
            Some(Action::WifiScan { fresh }) => netctl::spawn(Job::Scan { fresh }, net_tx.clone()),
            Some(Action::WifiConnect { ssid, psk }) => netctl::spawn(Job::Connect { ssid, psk }, net_tx.clone()),
            Some(Action::Ssh(on)) => {
                s.cfg.ssh = on;
                save_cfg(&s.cfg, &paths.cfg);
                netctl::spawn(Job::Ssh(on), net_tx.clone());
            }
            Some(Action::SshPassword(pw)) => netctl::spawn(Job::SshPassword(pw), net_tx.clone()),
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
                shot: None,
            };
            match run_game(&mut s, &g) {
                Ok(GameEnd::Quit) => return Ok(()),
                Ok(GameEnd::Back) => {}
                Err(e) => log::error!("o jogo não ligou: {e:#}"),
            }
            // O A/START que ligou o jogo, ou o atalho de saída, não contam
            // como aperto novo na lista.
            s.reset_menu_input();
            next = Instant::now();
            continue;
        }
        draw(&mut s, &mut assets, &mut target, &mut tube, &menu, now)?;
        s.canvas.present();

        next += frame;
        let t = Instant::now();
        if next > t {
            std::thread::sleep(next - t);
        } else {
            next = t;
        }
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
    tube: &mut Tube,
    menu: &Menu,
    now: f32,
) -> Result<()> {
    let pads = s.connected_pads();
    let mut p = Painter::new(&mut s.canvas, assets);
    menu.draw(&mut p, now, pads);
    p.render(target)?;
    let (ow, oh) = s.output_size();
    s.canvas.set_draw_color(sdl3::pixels::Color::RGB(0, 0, 0));
    s.canvas.clear();
    tube.draw(&mut s.canvas, target, (0, 0, ow, oh));
    Ok(())
}
