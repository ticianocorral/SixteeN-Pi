//! O RetroPlay_OS ligado: boot → console → lista → mídia entrando → jogo →
//! L+R+START+SELECT → de volta à lista. Telas passam pelo mesmo tubo do
//! jogo.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::Result;
use retroplay_domain::crt::CRT_WARP;
use retroplay_domain::{scan, Config, Console};

use crate::menu::{Action, Menu, Screen};
use crate::paint::{ui_target, Assets, Painter};
use crate::player::{run_game, GameArgs, GameEnd};
use crate::session::Session;
use crate::video::Tube;

/// Onde fica cada coisa. No Pi: `~/jogos`, `~/retroplay/{cores,saves,media}`.
pub struct Paths {
    pub jogos: PathBuf,
    pub cores: PathBuf,
    pub saves: PathBuf,
    pub media: PathBuf,
    /// BIOS do PSX.
    pub system: PathBuf,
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

pub fn run(cfg: Config, fullscreen: bool, paths: Paths, shot: Option<UiShot>) -> Result<()> {
    let mut s = Session::new(cfg, fullscreen, shot.is_some())?;
    let mut assets = Assets::new()?;
    let mut target = ui_target(&mut s.canvas)?;
    let mut tube = Tube::new(CRT_WARP);
    let lib = scan(&paths.jogos);
    log::info!("{} jogos em {}", lib.total(), paths.jogos.display());

    let start = Instant::now();
    let clock = |start: Instant| start.elapsed().as_secs_f32();
    let mut menu = Menu::new(lib, &paths.media, 0.0);

    if let Some(shot) = &shot {
        let now = 1000.0;
        let screen = match shot.screen.as_str() {
            "boot" => Screen::Boot,
            "consoles" => Screen::Consoles,
            "games" => Screen::Games,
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

    let frame = Duration::from_secs_f64(1.0 / 60.0);
    let mut next = Instant::now();
    loop {
        if s.poll().quit {
            return Ok(());
        }
        let (pressed, held) = s.menu_input();
        let now = clock(start);
        if let Some(Action::Launch { console, game }) = menu.update(pressed, held, now) {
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
