//! O binário `retroplay`.
//!
//! ```text
//! retroplay [opções]                       liga o sistema (boot → lista → jogo)
//!   --jogos DIR --cores DIR --saves DIR --media DIR --system DIR
//!   --cfg retroplay.cfg  --fullscreen
//!   --from-splash   o boot começa já com o logo (continua o splash do Pi)
//!   (padrão: ~/dados/{roms,saves,assets,bios} e ~/retroplay/cores)
//! retroplay shot boot|consoles|games|insert tela.bmp [--at S] [--console C] [opções]
//!                                          captura uma tela sem janela
//! retroplay import [--limit N] [--only TEXTO] [--jogos DIR] [--media DIR] [--sixteen REPO]
//! retroplay thumbs <pasta> [--out DIR]  cache de miniaturas dos .sixt (para mandar ao Pi)
//!                                          capas, cartuchos, discos e anos (no Mac)
//! retroplay splash <imagem> [--wait-drm] tela de boot direto no /dev/fb0 (Pi)
//! retroplay zaparoo-launchers [ROMS] [CTL] os launchers custom do Zaparoo Core (.toml)
//! retroplay ctl launch <SISTEMA> <jogo>    entrega um jogo ao app (launcher do Zaparoo);
//!                                          o mesmo que chamar o binário como `retroplay-ctl`
//! retroplay list [pasta-de-jogos]          lista o catálogo
//! retroplay play --core C --rom R [opções] roda um jogo só
//!   --console nes|snes|genesis|gameboy         (padrão: pela pasta/extensão)
//!   --cfg retroplay.cfg  --system DIR  --saves DIR  --media DIR
//!   --fullscreen
//!   --shot tela.bmp [--frames N] [--seq K]  sem janela: salva a tela (ou K
//!                                          quadros seguidos) e sai
//! ```

mod exit_modal;
mod import;
mod logo;
mod menu;
mod netctl;
mod paint;
mod pad;
mod player;
mod power;
mod session;
mod sfx;
mod shot;
mod facts;
mod splash;
mod sysinfo;
mod updater;
mod system;
mod thumbs;
mod video;
mod watchdog;
mod zap;

use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, Context, Result};
use retroplay_domain::{scan, Config, Console};

fn main() -> Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    // Chamado como `retroplay-ctl` (link simbólico): o launcher do Zaparoo.
    let argv0 = std::env::args().next().unwrap_or_default();
    if Path::new(&argv0).file_name().and_then(|n| n.to_str()) == Some("retroplay-ctl") {
        return zap::ctl_main(&args);
    }
    match args.first().map(String::as_str) {
        Some("ctl") => zap::ctl_main(&args[1..]),
        Some("zaparoo-launchers") => {
            let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
            let roms = args.get(1).map(PathBuf::from).unwrap_or_else(|| home.join("dados").join("roms"));
            let ctl = args.get(2).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/usr/local/bin/retroplay-ctl"));
            print!("{}", retroplay_domain::zaparoo::launchers_toml(&roms, &ctl));
            Ok(())
        }
        Some("play") => play(&args[1..]),
        Some("list") => list(&args[1..]),
        Some("import") => import_cmd(&args[1..]),
        Some("thumbs") => thumbs_cmd(&args[1..]),
        Some("splash") => match args.get(1) {
            Some(p) => splash::run(Path::new(p), args.iter().any(|a| a == "--wait-drm")),
            None => bail!("uso: retroplay splash <imagem> [--wait-drm]"),
        },
        Some("shot") => system_cmd(&args[1..], true),
        _ => system_cmd(&args, false),
    }
}

/// `retroplay thumbs <pasta> [--out DIR]`: faz no Mac (com todos os
/// núcleos) o cache de miniaturas dos `.sixt` de `<pasta>` (e das
/// subpastas de console), no mesmo formato do Pi, para mandar pronto para
/// `~/retroplay/cache/art/` (`scripts/thumbs-pi.sh`). No Pi 3 a primeira
/// leva leva ~0,6 s por arte; aqui, segundos para a biblioteca inteira.
fn thumbs_cmd(args: &[String]) -> Result<()> {
    let mut out = PathBuf::from("target/thumbs");
    let mut dirs = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--out" => out = PathBuf::from(it.next().ok_or_else(|| anyhow!("--out precisa de um valor"))?),
            other if other.starts_with("--") => bail!("opção desconhecida: {other}"),
            other => dirs.push(PathBuf::from(other)),
        }
    }
    if dirs.is_empty() {
        bail!("uso: retroplay thumbs <pasta com .sixt> [--out DIR]");
    }
    let mut games = Vec::new();
    for dir in &dirs {
        let sub = std::fs::read_dir(dir).with_context(|| format!("lendo {}", dir.display()))?;
        let mut found: Vec<PathBuf> = sub.filter_map(|e| e.ok().map(|e| e.path())).collect();
        // As pastas de console (`roms/snes/`), um nível abaixo.
        for d in found.clone().into_iter().filter(|p| p.is_dir()) {
            if let Ok(rd) = std::fs::read_dir(&d) {
                found.extend(rd.filter_map(|e| e.ok().map(|e| e.path())));
            }
        }
        for p in found.into_iter().filter(|p| retroplay_domain::sixt::is_sixt(p) && p.is_file()) {
            match guess_console(&p) {
                Some(c) => games.push((c, p)),
                None => log::warn!("{}: console desconhecido, pulado", p.display()),
            }
        }
    }
    games.sort_by(|a, b| a.1.cmp(&b.1));
    // O painel nos dois tamanhos (720p e 1080p): serve para qualquer Pi.
    // A arte de `assets/` não entra: ela já vem no tamanho do `import`.
    let jobs = menu::art_jobs(Path::new("/nada"), &games, &[1.0, menu::panel_scale(1080)]);
    let started = std::time::Instant::now();
    let made = thumbs::generate(out.clone(), jobs);
    println!(
        "{} jogos, {made} miniaturas novas em {} ({:.1} s)",
        games.len(),
        out.display(),
        started.elapsed().as_secs_f32()
    );
    Ok(())
}

/// `retroplay import`: por padrão lê os apps instalados no Mac e os
/// repositório irmão (`../sixteen`) e grava em `./media`.
fn import_cmd(args: &[String]) -> Result<()> {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    let support = home.join("Library/Application Support");
    let mut jogos = home.join("jogos");
    let mut media = PathBuf::from("media");
    let mut sixteen = PathBuf::from("../sixteen");
    let mut limit = None;
    let mut only = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().cloned().ok_or_else(|| anyhow!("{a} precisa de um valor"));
        match a.as_str() {
            "--jogos" => jogos = PathBuf::from(val()?),
            "--media" => media = PathBuf::from(val()?),
            "--sixteen" => sixteen = PathBuf::from(val()?),
            "--limit" => limit = Some(val()?.parse()?),
            "--only" => only = Some(val()?),
            other => bail!("opção desconhecida: {other}"),
        }
    }
    import::run(import::ImportArgs {
        jogos,
        media,
        limit,
        only,
        sources: vec![
            import::Source {
                console: Console::Snes,
                assets: support.join("SixteeN/assets"),
                infos: sixteen.join("crates/domain/src/infos_data.txt"),
            },
        ],
        fallback_roms: vec![
            (Console::Snes, support.join("SixteeN/roms")),
        ],
    })
}

/// `retroplay` e `retroplay shot ...`.
fn system_cmd(args: &[String], shot: bool) -> Result<()> {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    // O sistema em ~/retroplay; o que é do jogador em ~/dados, a pasta da
    // rede: roms/, saves/, assets/, bios/.
    let app = home.join("retroplay");
    let dados = home.join("dados");
    let mut paths = system::Paths {
        jogos: dados.join("roms"),
        cores: app.join("cores"),
        saves: dados.join("saves"),
        media: dados.join("assets"),
        system: dados.join("bios"),
        cfg: PathBuf::new(),
    };
    let mut cfg_path = app.join("retroplay.cfg");
    let mut fullscreen = false;
    let mut from_splash = false;
    let mut positional = Vec::new();
    let mut at = 1.0f32;
    let mut console = None;

    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().cloned().ok_or_else(|| anyhow!("{a} precisa de um valor"));
        match a.as_str() {
            "--jogos" => paths.jogos = PathBuf::from(val()?),
            "--cores" => paths.cores = PathBuf::from(val()?),
            "--saves" => paths.saves = PathBuf::from(val()?),
            "--media" => paths.media = PathBuf::from(val()?),
            "--system" => paths.system = PathBuf::from(val()?),
            "--cfg" => cfg_path = PathBuf::from(val()?),
            "--fullscreen" => fullscreen = true,
            "--from-splash" => from_splash = true,
            "--at" => at = val()?.parse()?,
            "--console" => {
                let v = val()?;
                console = Some(
                    Console::ALL
                        .into_iter()
                        .find(|c| c.dir_name() == v)
                        .ok_or_else(|| anyhow!("console desconhecido: {v}"))?,
                )
            }
            other if other.starts_with("--") => bail!("opção desconhecida: {other}"),
            other => positional.push(other.to_string()),
        }
    }
    let cfg = read_cfg(&cfg_path);
    paths.cfg = cfg_path;
    if !shot || positional.first().is_some_and(|s| s == "scroll") {
        // As miniaturas das artes grandes (as dos `.sixt`), fora da pasta
        // da rede.
        thumbs::set_dir(app.join("cache").join("art"));
    }
    let ui_shot = if shot {
        let [screen, out] = positional.as_slice() else {
            bail!("uso: retroplay shot boot|consoles|games|insert tela.bmp");
        };
        Some(system::UiShot { screen: screen.clone(), out: PathBuf::from(out), at, console })
    } else {
        None
    };
    system::run(cfg, fullscreen, from_splash, paths, ui_shot)
}

fn read_cfg(path: &Path) -> Config {
    match std::fs::read_to_string(path) {
        Ok(text) => Config::parse(&text),
        Err(_) => Config::default(),
    }
}

/// Descobre o console pela pasta (`jogos/snes/...`) ou pela extensão.
fn guess_console(rom: &Path) -> Option<Console> {
    let parent = rom.parent().and_then(|p| p.file_name()).and_then(|n| n.to_str());
    if let Some(c) = Console::ALL.into_iter().find(|c| Some(c.dir_name()) == parent) {
        return Some(c);
    }
    let ext = rom.extension()?.to_str()?;
    // `.sixt`: a extensão da ROM guardada dentro dele diz o console.
    if retroplay_domain::sixt::is_sixt(rom) {
        let name = retroplay_domain::sixt::Sixt::open(rom).ok()?.manifest().ok()?.rom_name;
        let inner = Path::new(&name);
        if retroplay_domain::sixt::is_sixt(inner) || inner.parent().is_some_and(|p| !p.as_os_str().is_empty()) {
            return None;
        }
        return guess_console(inner);
    }
    let mut hits = Console::ALL.into_iter().filter(|c| c.accepts(ext) && ext != "zip" && ext != "bin");
    let first = hits.next()?;
    hits.next().is_none().then_some(first)
}

fn play(args: &[String]) -> Result<()> {
    let mut core = None;
    let mut rom = None;
    let mut console = None;
    let mut cfg_path = PathBuf::from("retroplay.cfg");
    let mut system_dir = PathBuf::from("system");
    let mut seq = 0u32;
    let mut save_dir = PathBuf::from("saves");
    let mut media = PathBuf::from("media");
    let mut fullscreen = false;
    let mut shot = None;
    let mut frames = 240u32;

    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().cloned().ok_or_else(|| anyhow!("{a} precisa de um valor"));
        match a.as_str() {
            "--core" => core = Some(PathBuf::from(val()?)),
            "--rom" => rom = Some(PathBuf::from(val()?)),
            "--console" => {
                let v = val()?;
                console = Some(
                    Console::ALL
                        .into_iter()
                        .find(|c| c.dir_name() == v)
                        .ok_or_else(|| anyhow!("console desconhecido: {v}"))?,
                )
            }
            "--cfg" => cfg_path = PathBuf::from(val()?),
            "--system" => system_dir = PathBuf::from(val()?),
            "--saves" => save_dir = PathBuf::from(val()?),
            "--media" => media = PathBuf::from(val()?),
            "--fullscreen" => fullscreen = true,
            "--shot" => shot = Some(PathBuf::from(val()?)),
            "--frames" => frames = val()?.parse()?,
            "--seq" => seq = val()?.parse()?,
            other => bail!("opção desconhecida: {other}"),
        }
    }
    let core = core.ok_or_else(|| anyhow!("falta --core"))?;
    let rom = rom.ok_or_else(|| anyhow!("falta --rom"))?;
    let console = match console.or_else(|| guess_console(&rom)) {
        Some(c) => c,
        None => bail!("não deu para saber o console de {}; use --console", rom.display()),
    };
    let cfg = read_cfg(&cfg_path);
    log::info!(
        "{} · sinal {:?} · {}x{} · {}",
        console.label(),
        console.signal(),
        cfg.width,
        cfg.height,
        cfg.aspect.as_str()
    );
    player::play(
        cfg,
        fullscreen,
        player::GameArgs {
            core,
            rom,
            console,
            system_dir,
            save_dir,
            media,
            shot: shot.map(|p| (p, frames)),
            shot_seq: seq,
        },
    )
}

fn list(args: &[String]) -> Result<()> {
    let roms = args.first().map(PathBuf::from).unwrap_or_else(|| PathBuf::from("roms"));
    let cfg_path = args.get(1).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("retroplay.cfg"));
    let cfg = read_cfg(&cfg_path);
    log::info!(
        "saída {}x{}, jogo em {}, rede {}",
        cfg.width,
        cfg.height,
        cfg.aspect.as_str(),
        if cfg.network { "ligada" } else { "desligada" }
    );

    let lib = scan(&roms);
    if lib.consoles.is_empty() {
        println!("Nenhum jogo em {}. Crie snes/, nes/, genesis/ ou gameboy/ lá dentro.", roms.display());
        return Ok(());
    }
    for (tab, games) in &lib.consoles {
        println!("{} · {} jogos", tab.label(), games.len());
        for console in Console::ALL {
            let n = games.iter().filter(|g| g.console == console).count();
            if n > 0 {
                println!("  {} · {n} jogos · core {} · sinal {:?}", console.label(), console.core(), console.signal());
            }
        }
        for g in games {
            println!("  {} ({})", g.title, g.console.label());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn console_from_folder_or_extension() {
        assert_eq!(guess_console(Path::new("/j/snes/Jogo (USA).zip")), Some(Console::Snes));
        assert_eq!(guess_console(Path::new("/x/Jogo.sfc")), Some(Console::Snes));
        assert_eq!(guess_console(Path::new("/x/Jogo.gbc")), Some(Console::Gb));
        assert_eq!(guess_console(Path::new("/x/Jogo.zip")), None);
    }

    #[test]
    fn console_of_a_loose_sixt_comes_from_the_rom_inside() {
        let dir = std::env::temp_dir().join(format!("retroplay-guess-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("Jogo (USA).sixt");
        retroplay_domain::sixt::Builder::new(b"rom", "Jogo (USA).nes").write(&f).unwrap();
        assert_eq!(guess_console(&f), Some(Console::Nes));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
