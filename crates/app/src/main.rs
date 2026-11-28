//! O binário `tubo`. Por enquanto só lê a config e a pasta de jogos e
//! imprime o catálogo: a tela (SDL3 kmsdrm), o tubo e os cores entram na
//! Fase 0 (`docs/plano.md`).
//!
//! Uso: `tubo [pasta-de-jogos] [tubo.cfg]`

use std::path::PathBuf;

use anyhow::Result;
use tubo_domain::{scan, Config};

fn main() -> Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    let mut args = std::env::args_os().skip(1);
    let roms = args.next().map(PathBuf::from).unwrap_or_else(|| PathBuf::from("roms"));
    let cfg_path = args.next().map(PathBuf::from).unwrap_or_else(|| PathBuf::from("tubo.cfg"));

    let cfg = match std::fs::read_to_string(&cfg_path) {
        Ok(text) => Config::parse(&text),
        Err(_) => {
            log::info!("{} não existe, usando o padrão", cfg_path.display());
            Config::default()
        }
    };
    log::info!(
        "saída {}x{}, jogo em {}, rede {}",
        cfg.width,
        cfg.height,
        cfg.aspect.as_str(),
        if cfg.network { "ligada" } else { "desligada" }
    );

    let lib = scan(&roms);
    if lib.consoles.is_empty() {
        println!("Nenhum jogo em {}. Crie nes/, snes/, psx/ ou genesis/ lá dentro.", roms.display());
        return Ok(());
    }
    for (console, games) in &lib.consoles {
        println!(
            "{} · {} jogos · core {} · sinal {:?}",
            console.label(),
            games.len(),
            console.core(),
            console.signal()
        );
        for g in games {
            println!("  {}", g.title);
        }
    }
    Ok(())
}
