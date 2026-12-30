//! `retroplay import`: monta a pasta de assets (`media/` no Mac, `assets/`
//! na pasta da rede do Pi) a partir do SixteeN (SNES),
//! para cada ROM:
//!
//! - `<console>/cover/<rom>.png`: a capa, reduzida para caber em 600×388 (a
//!   caixa da lista, 1:1, nunca ampliada);
//! - `<console>/backcover/<rom>.png`: a contracapa, na mesma caixa;
//! - `<console>/cart/<rom>.png`: a mídia, o cartucho em 384×246;
//! - `<console>/logo/<rom>.png`: a logo do jogo, para o painel do "4:3 +
//!   console";
//! - `<console>/infos/<rom>.txt`: ano, editora, região, nota e tempo para
//!   zerar, das tabelas `infos_data.txt`. O que já está no arquivo fica
//!   (pode ter sido editado à mão); só o que falta é completado.
//!
//! Roda no Mac (onde estão os apps e as artes); depois `deploy-pi.sh`
//! manda a pasta para o Pi. Rodar de novo só refaz o que mudou.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use anyhow::{Context, Result};
use retroplay_domain::cover::COVER_BOX;
use retroplay_domain::import::{find_art, YearTable};
use retroplay_domain::info::{info_file, parse_info};
use retroplay_domain::media::LOGO_BOX;
use retroplay_domain::media::CARTRIDGE_BOX;
use retroplay_domain::{fit_without_upscale, scan, Console};

/// De onde vêm as artes e os anos de um console.
pub struct Source {
    pub console: Console,
    /// `assets/` do app instalado (cover/, cartridge/, disc/).
    pub assets: PathBuf,
    /// `infos_data.txt` do repositório do app.
    pub infos: PathBuf,
}

pub struct ImportArgs {
    pub jogos: PathBuf,
    pub media: PathBuf,
    pub sources: Vec<Source>,
    /// Amostra: no máximo N jogos de cada console, só os que têm arte (os
    /// com foto da mídia e capa primeiro). `None` = todos.
    pub limit: Option<usize>,
    /// Só os jogos cujo nome contém este texto (sem diferenciar maiúsculas).
    pub only: Option<String>,
    /// Pastas de ROM extras por console, quando `jogos/<console>` não existe
    /// (no Mac: as ROMs dos próprios apps).
    pub fallback_roms: Vec<(Console, PathBuf)>,
}

#[derive(Default)]
struct Count {
    games: usize,
    covers: usize,
    backs: usize,
    logos: usize,
    media: usize,
    years: usize,
    skipped: usize,
}

fn list_files(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .map(|it| {
            it.filter_map(|e| e.ok())
                .filter(|e| e.path().is_file())
                .filter_map(|e| e.file_name().into_string().ok())
                .filter(|n| !n.starts_with('.'))
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

fn mtime(p: &Path) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

/// Reduz `src` para caber em `max` (sem ampliar) e grava PNG em `dst`.
/// Pula se `dst` já é mais novo que `src`. Devolve se gravou.
fn resize_into(src: &Path, dst: &Path, max: (u32, u32)) -> Result<bool> {
    if let (Some(a), Some(b)) = (mtime(src), mtime(dst)) {
        if b >= a {
            return Ok(false);
        }
    }
    let img = image::open(src).with_context(|| format!("abrindo {}", src.display()))?;
    let (w, h) = fit_without_upscale((img.width(), img.height()), max);
    let img = if (w, h) == (img.width(), img.height()) {
        img.to_rgba8()
    } else {
        crate::paint::resize_rgba(img.to_rgba8(), w, h)
    };
    if let Some(d) = dst.parent() {
        std::fs::create_dir_all(d)?;
    }
    img.save(dst).with_context(|| format!("gravando {}", dst.display()))?;
    Ok(true)
}

/// CRC32 da ROM de SNES, como o SixteeN calcula (sem o cabeçalho de 512
/// bytes de copiadora). Lê de dentro do `.zip`.
fn snes_crc(rom: &Path) -> Option<String> {
    let bytes = if rom.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("zip")) {
        let mut zip = zip::ZipArchive::new(std::fs::File::open(rom).ok()?).ok()?;
        let mut found = None;
        for i in 0..zip.len() {
            let mut e = zip.by_index(i).ok()?;
            let name = e.name().ok()?.to_string();
            let ext = Path::new(&name).extension().and_then(|x| x.to_str()).unwrap_or("");
            if Console::Snes.accepts(ext) && ext != "zip" {
                let mut v = Vec::new();
                e.read_to_end(&mut v).ok()?;
                found = Some(v);
                break;
            }
        }
        found?
    } else {
        std::fs::read(rom).ok()?
    };
    let header = if bytes.len() % 1024 == 512 { 512 } else { 0 };
    Some(format!("{:08X}", crc32fast::hash(&bytes[header..])))
}

pub fn run(args: ImportArgs) -> Result<()> {
    for src in &args.sources {
        let console = src.console;
        let mut roms_root = args.jogos.clone();
        if !roms_root.join(console.dir_name()).is_dir() {
            // Sem jogos/<console>: usa a pasta de ROMs do app, montando uma
            // visão com o nome do console.
            if let Some((_, dir)) = args.fallback_roms.iter().find(|(c, _)| *c == console) {
                roms_root = staging_root(console, dir)?;
            }
        }
        let lib = scan(&roms_root);
        let games: Vec<retroplay_domain::Game> = lib.games.iter().filter(|g| g.console == console).cloned().collect();
        if games.is_empty() {
            println!("{}: nenhum jogo em {}", console.label(), roms_root.join(console.dir_name()).display());
            continue;
        };

        let mut years = YearTable::default();
        match std::fs::read_to_string(&src.infos) {
            Ok(t) => years.add_infos_data(&t),
            Err(e) => println!("{}: sem tabela de anos ({}: {e})", console.label(), src.infos.display()),
        }
        let covers = list_files(&src.assets.join("cover"));
        let backs = list_files(&src.assets.join("backcover"));
        let logos = list_files(&src.assets.join("logo"));
        // No app a mídia fica em cartridge/; aqui sai em cart/.
        let (media_dir, media_box) = ("cartridge", CARTRIDGE_BOX);
        let medias = list_files(&src.assets.join(media_dir));
        let out = args.media.join(console.dir_name());

        let mut chosen: Vec<&retroplay_domain::Game> = games.iter().collect();
        if let Some(only) = &args.only {
            let only = only.to_lowercase();
            chosen.retain(|g| g.title.to_lowercase().contains(&only));
        }
        if let Some(limit) = args.limit {
            // Amostra: primeiro os jogos com foto da mídia e capa.
            let score = |g: &retroplay_domain::Game| {
                let stem = g.path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
                2 * find_art(stem, &medias).is_some() as u8 + find_art(stem, &covers).is_some() as u8
            };
            // Só entram jogos que têm alguma arte (capa ou mídia).
            chosen.retain(|g| score(g) > 0);
            chosen.sort_by_key(|g| std::cmp::Reverse(score(g)));
            chosen.truncate(limit);
        }

        let mut n = Count::default();
        for g in chosen {
            n.games += 1;
            let stem = g.path.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
            if let Some(f) = find_art(&stem, &covers) {
                match resize_into(&src.assets.join("cover").join(f), &out.join("cover").join(format!("{stem}.png")), COVER_BOX) {
                    Ok(true) => n.covers += 1,
                    Ok(false) => n.skipped += 1,
                    Err(e) => println!("  capa de {stem}: {e:#}"),
                }
            }
            if let Some(f) = find_art(&stem, &backs) {
                match resize_into(&src.assets.join("backcover").join(f), &out.join("backcover").join(format!("{stem}.png")), COVER_BOX) {
                    Ok(true) => n.backs += 1,
                    Ok(false) => n.skipped += 1,
                    Err(e) => println!("  contracapa de {stem}: {e:#}"),
                }
            }
            if let Some(f) = find_art(&stem, &logos) {
                match resize_into(&src.assets.join("logo").join(f), &out.join("logo").join(format!("{stem}.png")), LOGO_BOX) {
                    Ok(true) => n.logos += 1,
                    Ok(false) => n.skipped += 1,
                    Err(e) => println!("  logo de {stem}: {e:#}"),
                }
            }
            if let Some(f) = find_art(&stem, &medias) {
                match resize_into(&src.assets.join(media_dir).join(f), &out.join(console.media_dir()).join(format!("{stem}.png")), media_box) {
                    Ok(true) => n.media += 1,
                    Ok(false) => n.skipped += 1,
                    Err(e) => println!("  {media_dir} de {stem}: {e:#}"),
                }
            }
            let crc = if console == Console::Snes { snes_crc(&g.path) } else { None };
            if let Some(found) = years.get(&stem, crc.as_deref()) {
                // O que já está no arquivo fica (pode ter sido editado); só
                // completa o que falta.
                let file = out.join("infos").join(format!("{stem}.txt"));
                let old = std::fs::read_to_string(&file).map(|t| parse_info(&t)).unwrap_or_default();
                let mut info = old.clone();
                info.fill_from(found);
                if info != old || !file.exists() {
                    std::fs::create_dir_all(out.join("infos"))?;
                    std::fs::write(&file, info_file(&stem, &info))?;
                }
                n.years += 1;
            }
        }

        let have = |d: &str| list_files(&out.join(d)).len();
        println!(
            "{}: {} jogos · capas {} ({} novas) · contracapas {} ({} novas) · logos {} ({} novas) · {} {} ({} novos) · infos {} · iguais pulados {}",
            console.label(),
            n.games,
            have("cover"),
            n.covers,
            have("backcover"),
            n.backs,
            have("logo"),
            n.logos,
            if media_dir == "disc" { "discos" } else { "cartuchos" },
            have(console.media_dir()),
            n.media,
            n.years,
            n.skipped
        );
    }
    println!("pronto: {}", args.media.display());
    Ok(())
}

/// Uma pasta temporária `<console>/` apontando para as ROMs de `dir`, para o
/// `scan` (que espera `jogos/<console>/`) enxergar a pasta de um app.
fn staging_root(console: Console, dir: &Path) -> Result<PathBuf> {
    let root = std::env::temp_dir().join(format!("retroplay-import-{}", std::process::id()));
    let link = root.join(console.dir_name());
    std::fs::create_dir_all(&root)?;
    if !link.exists() {
        #[cfg(unix)]
        std::os::unix::fs::symlink(dir, &link).with_context(|| format!("ligando {}", dir.display()))?;
    }
    Ok(root)
}
