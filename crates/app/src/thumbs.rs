//! As imagens das telas (capas, cartuchos, logos, páginas do manual) saem
//! daqui, reduzidas para o tamanho em que aparecem, com o mesmo cache em
//! disco do SixteeN (`decode_art_cached` da estante).
//!
//! A arte de um `.sixt` é de altíssima resolução (capas de ~2000 px,
//! scans maiores): no Pi 3, abrir e reduzir uma delas leva de meio a alguns
//! segundos. A primeira vez que uma arte é pedida num tamanho, a miniatura
//! vai para `~/retroplay/cache/art/`; nas próximas, ela sai de lá em
//! poucos ms. A chave leva o caminho, o tamanho pedido e o tamanho e a data
//! do arquivo de origem (o `.sixt` inteiro, para arte de dentro dele):
//! trocou a arte, a chave muda sozinha.
//!
//! Além do que a tela pede, uma thread ([`warm`]) prepara em segundo plano
//! as miniaturas de todos os jogos em `.sixt` assim que a biblioteca é
//! lida, para a lista já rolar liso na primeira passada. Ela para enquanto
//! um jogo roda ([`pause`]).
//!
//! Diferença do SixteeN: a miniatura sem transparência (capas, a maioria
//! dos cartuchos) é gravada em JPEG de alta qualidade em vez de PNG. No
//! cartão do Pi ela ocupa ~1/5 e abre mais rápido; com transparência
//! (logos, cartuchos recortados), PNG.

use std::collections::HashMap;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use image::{ImageReader, Limits, RgbaImage};
use retroplay_domain::{fit_without_upscale, sixt};

/// Lado máximo de uma arte de origem (o mesmo teto do SixteeN).
const MAX_SIDE: u32 = 8192;
/// Memória máxima de um decode. Com 2 aberturas da tela e a thread de
/// fundo juntas, o pior caso fica perto de 500 MB transitórios no Pi
/// (1 GB, dividido com a GPU); um scan de 4000×5600 (90 MB) passa.
const MAX_ALLOC: u64 = 160 * 1024 * 1024;
/// Qualidade do JPEG das miniaturas: sem diferença visível da original.
const JPEG_QUALITY: u8 = 92;
/// Teto do cache em disco; passou, as miniaturas mais antigas saem.
const CACHE_LIMIT: u64 = 768 * 1024 * 1024;

static DIR: OnceLock<PathBuf> = OnceLock::new();
static PAUSED: AtomicBool = AtomicBool::new(false);

/// Liga o cache em `dir` (sem isto, nas capturas e nos testes, nada é
/// gravado).
pub fn set_dir(dir: PathBuf) {
    let _ = DIR.set(dir);
}

/// Para (ou retoma) a thread de fundo: enquanto o jogo roda, a CPU é dele.
pub fn pause(on: bool) {
    PAUSED.store(on, Ordering::Relaxed);
}

fn limits() -> Limits {
    let mut l = Limits::default();
    l.max_image_width = Some(MAX_SIDE);
    l.max_image_height = Some(MAX_SIDE);
    l.max_alloc = Some(MAX_ALLOC);
    l
}

/// Abre `path` (arquivo ou caminho virtual de `.sixt`) reduzido para caber
/// em `max`, nunca ampliado. Usa e enche o cache.
pub fn load(path: &Path, max: (u32, u32)) -> Option<RgbaImage> {
    if max.0 == 0 || max.1 == 0 {
        return None;
    }
    let key = cache_key(path, max);
    if let Some(img) = key.as_deref().and_then(read_cached) {
        return Some(img);
    }
    let bytes = sixt::read_path(path).ok()?;
    let mut reader = ImageReader::new(Cursor::new(&bytes[..])).with_guessed_format().ok()?;
    reader.limits(limits());
    let img = match reader.decode() {
        Ok(i) => i,
        Err(e) => {
            log::warn!("{}: {e}", path.display());
            return None;
        }
    };
    let (sw, sh) = (img.width(), img.height());
    let (w, h) = fit_without_upscale((sw, sh), max);
    if (w, h) == (sw, sh) {
        // Já no tamanho (a arte do `retroplay import`): nada a guardar.
        return Some(img.to_rgba8());
    }
    let mut rgba = img.to_rgba8();
    drop(img);
    // Arte muito maior que o alvo: primeiro uma redução rápida por média
    // (a do SixteeN) até o dobro, depois o Lanczos fino. Só o Lanczos numa
    // capa de 2000 px para 560 levava segundos no Pi 3.
    if sw > w * 2 && sh > h * 2 {
        rgba = image::imageops::thumbnail(&rgba, w * 2, h * 2);
    }
    let out = crate::paint::resize_rgba(rgba, w, h);
    if let Some(key) = key {
        write_cached(&key, &out);
    }
    Some(out)
}

/// O tamanho de uma imagem sem decodificar os pixels (lembrado: o painel
/// pergunta a cada desenho).
pub fn dimensions(path: &Path) -> Option<(u32, u32)> {
    type Seen = Mutex<HashMap<PathBuf, Option<(u32, u32)>>>;
    static SEEN: OnceLock<Seen> = OnceLock::new();
    let seen = SEEN.get_or_init(Default::default);
    if let Some(d) = seen.lock().ok()?.get(path) {
        return *d;
    }
    let d = match sixt::split(path) {
        Some(_) => sixt::read_path(path)
            .ok()
            .and_then(|b| ImageReader::new(Cursor::new(b)).with_guessed_format().ok()?.into_dimensions().ok()),
        None => image::image_dimensions(path).ok(),
    };
    seen.lock().ok()?.insert(path.to_path_buf(), d);
    d
}

/// O nome-base do arquivo de cache de `path` em `max` (sem extensão), ou
/// `None` sem cache ligado ou se a origem não existe.
fn cache_key(path: &Path, max: (u32, u32)) -> Option<PathBuf> {
    use std::hash::{Hash, Hasher};
    let dir = DIR.get()?;
    let origin = sixt::split(path).map(|(f, _)| f).unwrap_or_else(|| path.to_path_buf());
    let meta = std::fs::metadata(&origin).ok()?;
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (path, meta.len(), mtime, max).hash(&mut h);
    Some(dir.join(format!("{:016x}", h.finish())))
}

fn read_cached(key: &Path) -> Option<RgbaImage> {
    ["jpg", "png"].iter().find_map(|ext| {
        let f = key.with_extension(ext);
        let bytes = std::fs::read(&f).ok()?;
        match image::load_from_memory(&bytes) {
            Ok(i) => Some(i.to_rgba8()),
            Err(_) => {
                // Meio gravado ou estragado: some e é refeito.
                let _ = std::fs::remove_file(&f);
                None
            }
        }
    })
}

fn is_cached(key: &Path) -> bool {
    key.with_extension("jpg").is_file() || key.with_extension("png").is_file()
}

fn write_cached(key: &Path, img: &RgbaImage) {
    let Some(dir) = key.parent() else {
        return;
    };
    let _ = std::fs::create_dir_all(dir);
    let opaque = img.pixels().all(|p| p[3] == 255);
    let mut bytes = Vec::new();
    let ok = if opaque {
        let rgb = image::DynamicImage::ImageRgba8(img.clone()).to_rgb8();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, JPEG_QUALITY).encode_image(&rgb).is_ok()
    } else {
        img.write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png).is_ok()
    };
    if !ok {
        return;
    }
    // Temporário + rename: duas threads (ou faltar energia no meio) nunca
    // deixam uma miniatura pela metade no lugar da chave.
    let final_path = key.with_extension(if opaque { "jpg" } else { "png" });
    let tmp = key.with_extension(format!("tmp{:?}", std::thread::current().id()).replace(['(', ')'], ""));
    if std::fs::write(&tmp, &bytes).and_then(|_| std::fs::rename(&tmp, &final_path)).is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
}

/// Apaga as miniaturas mais antigas até o cache caber em `limit` (com
/// folga, para não podar a cada boot).
fn prune(dir: &Path, limit: u64) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<(std::time::SystemTime, u64, PathBuf)> = rd
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            m.is_file().then(|| (m.modified().unwrap_or(std::time::UNIX_EPOCH), m.len(), e.path()))
        })
        .collect();
    let mut total: u64 = files.iter().map(|f| f.1).sum();
    if total <= limit {
        return;
    }
    files.sort_by_key(|f| f.0);
    for (_, len, path) in files {
        if total <= limit * 3 / 4 {
            break;
        }
        if std::fs::remove_file(&path).is_ok() {
            total = total.saturating_sub(len);
        }
    }
    log::info!("cache de miniaturas podado para {} MB", total / (1024 * 1024));
}

/// Prepara em segundo plano as miniaturas de `jobs` (caminho e tamanho)
/// que ainda não estão no cache, uma por vez. Uma chamada nova substitui a
/// fila da anterior (a biblioteca foi lida de novo).
/// A lista é montada já na thread (abrir o índice de centenas de `.sixt`
/// no cartão não cabe no quadro).
pub fn warm(jobs: impl FnOnce() -> Vec<(PathBuf, (u32, u32))> + Send + 'static) {
    static GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let Some(dir) = DIR.get().cloned() else {
        return;
    };
    let gen = GEN.fetch_add(1, Ordering::AcqRel) + 1;
    let spawned = std::thread::Builder::new().name("miniaturas".into()).spawn(move || {
        prune(&dir, CACHE_LIMIT);
        let jobs = jobs();
        let started = std::time::Instant::now();
        let mut made = 0usize;
        for (path, max) in jobs {
            while PAUSED.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(500));
            }
            if GEN.load(Ordering::Acquire) != gen {
                return;
            }
            if cache_key(&path, max).is_some_and(|k| !is_cached(&k)) && load(&path, max).is_some() {
                made += 1;
                // Folga entre uma e outra: a lista e o som não engasgam.
                std::thread::sleep(Duration::from_millis(30));
            }
        }
        if made > 0 {
            log::info!("{made} miniaturas novas em {:.1} s", started.elapsed().as_secs_f32());
        }
    });
    if let Err(e) = spawned {
        log::warn!("thread das miniaturas: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(w: u32, h: u32, alpha: u8) -> Vec<u8> {
        let img = RgbaImage::from_pixel(w, h, image::Rgba([200, 40, 40, alpha]));
        let mut out = Cursor::new(Vec::new());
        img.write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }

    #[test]
    fn big_sixt_art_is_reduced_and_cached() {
        let root = std::env::temp_dir().join(format!("retroplay-thumbs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        set_dir(root.join("cache"));
        let game = root.join("Game (USA).sixt");
        let mut b = sixt::Builder::new(b"rom", "Game (USA).sfc");
        b.asset("box.png", png(2000, 1500, 255)).unwrap();
        b.asset("logo.png", png(1200, 400, 128)).unwrap();
        b.write(&game).unwrap();

        let cover = game.join("box.png");
        let img = load(&cover, (560, 420)).unwrap();
        assert_eq!(img.dimensions(), (560, 420));
        let key = cache_key(&cover, (560, 420)).unwrap();
        assert!(key.with_extension("jpg").is_file(), "capa opaca em JPEG");
        // Do cache, igual.
        assert_eq!(read_cached(&key).unwrap().dimensions(), (560, 420));

        let logo = load(&game.join("logo.png"), (284, 80)).unwrap();
        assert_eq!(logo.dimensions(), (240, 80));
        assert!(cache_key(&game.join("logo.png"), (284, 80)).unwrap().with_extension("png").is_file());

        assert_eq!(dimensions(&cover), Some((2000, 1500)));
        assert!(load(&game.join("nada.png"), (560, 420)).is_none());

        // Arte pequena, já no tamanho: não vai para o cache.
        std::fs::write(root.join("p.png"), png(100, 50, 255)).unwrap();
        assert_eq!(load(&root.join("p.png"), (560, 420)).unwrap().dimensions(), (100, 50));
        assert!(!is_cached(&cache_key(&root.join("p.png"), (560, 420)).unwrap()));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn prune_drops_the_oldest_until_it_fits() {
        let dir = std::env::temp_dir().join(format!("retroplay-thumbs-prune-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for i in 0..4 {
            std::fs::write(dir.join(format!("{i}.jpg")), vec![0u8; 100]).unwrap();
            std::thread::sleep(Duration::from_millis(15));
        }
        prune(&dir, 250);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        assert!(dir.join("3.jpg").is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
