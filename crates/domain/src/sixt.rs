//! O contêiner `.sixt` do SixteeN (2.0): um arquivo por jogo com a ROM, a
//! arte, o manual e o preset do emulador. O SixteeN Pi só lê; os saves
//! continuam em `saves/<console>/<jogo>.srm`.
//!
//! Copiado de `sixteen/crates/domain/src/sixt.rs` (o formato é o mesmo, byte
//! a byte), sem o que o Pi não usa (o `RomId` com sha1 e o cabeçalho de
//! copiadora ficam por conta do SixteeN, que monta o arquivo).
//!
//! ```text
//! cabeçalho  SXTN | versão | flags | tamanho do índice | crc32 do índice   (16 bytes)
//! índice     nº de blocos, e por bloco: tipo, compressão, nome, offset,
//!            tamanho guardado, tamanho real, crc32 do conteúdo real
//! blocos     manifest.json | rom (zstd) | cover (arte do cartucho, PNG)
//!            | assets/... (box.png, logo.png, manual/001.jpg...) | config
//! ```
//!
//! Inteiros em little-endian. Abrir lê só o cabeçalho e o índice; cada bloco
//! é lido sob demanda e conferido pelo CRC32 do conteúdo descomprimido.
//!
//! **Caminhos virtuais.** Como no SixteeN, a arte de dentro do contêiner é
//! passada pelo app como caminho: `Aladdin (USA).sixt/box.png` é o asset
//! `box.png`, e `Aladdin (USA).sixt/cart.png` ([`CART`]) é o bloco `cover`.
//! Quem só passa `PathBuf` adiante não muda; quem lê bytes usa
//! [`read_path`].

use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

/// Extensão do arquivo.
pub const EXT: &str = "sixt";

/// Nome virtual do bloco `cover` (a arte do cartucho).
pub const CART: &str = "cart.png";

const MAGIC: [u8; 4] = *b"SXTN";
const VERSION: u16 = 1;
const HEADER_LEN: usize = 16;
/// Tetos para um arquivo malformado ou hostil não pedir memória à toa (o
/// Pi 3 tem 1 GB, dividido com a GPU).
const MAX_INDEX: usize = 4 * 1024 * 1024;
const MAX_ENTRIES: usize = 10_000;
const MAX_ROM: u64 = 32 * 1024 * 1024;
const MAX_BLOCK: u64 = 512 * 1024 * 1024;
const MAX_SMALL_BLOCK: u64 = 1024 * 1024; // manifest, config
const MAX_ART_BLOCK: u64 = 32 * 1024 * 1024; // cartucho
const MAX_ASSET_BLOCK: u64 = 128 * 1024 * 1024; // manual, fotos, trilha
const MAX_TOTAL_RAW: u64 = 1024 * 1024 * 1024;
const INITIAL_RESERVE: u64 = 1024 * 1024;
/// Nível do zstd no [`Builder`] (o mesmo do SixteeN).
const ZSTD_LEVEL: i32 = 19;

fn max_raw(kind: Kind) -> u64 {
    match kind {
        Kind::Manifest | Kind::Config => MAX_SMALL_BLOCK,
        Kind::Rom => MAX_ROM,
        Kind::Cover => MAX_ART_BLOCK,
        Kind::Asset => MAX_ASSET_BLOCK,
    }
}

#[derive(Debug)]
pub enum SixtError {
    NotSixt,
    NewerVersion(u16),
    Malformed(&'static str),
    Corrupt(String),
    Missing(&'static str),
    Manifest(String),
    Io(std::io::Error),
}

impl std::fmt::Display for SixtError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SixtError::NotSixt => write!(f, "não é um arquivo .sixt"),
            SixtError::NewerVersion(v) => write!(f, ".sixt versão {v}, mais nova que este SixteeN Pi entende"),
            SixtError::Malformed(m) => write!(f, ".sixt malformado: {m}"),
            SixtError::Corrupt(b) => write!(f, "bloco {b} corrompido (crc32 não confere)"),
            SixtError::Missing(b) => write!(f, "o .sixt não tem {b}"),
            SixtError::Manifest(e) => write!(f, "manifest.json inválido: {e}"),
            SixtError::Io(e) => write!(f, "lendo .sixt: {e}"),
        }
    }
}

impl std::error::Error for SixtError {}

impl From<std::io::Error> for SixtError {
    fn from(e: std::io::Error) -> Self {
        SixtError::Io(e)
    }
}

/// O que um bloco guarda.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Manifest,
    Rom,
    /// A arte do cartucho, em PNG.
    Cover,
    /// Arquivo nomeado: `box.png`, `logo.png`, `backcover.png`,
    /// `manual.pdf`, `manual/001.jpg`, screenshots, trilha.
    Asset,
    /// Preset do emulador do SixteeN (o Pi ignora).
    Config,
}

impl Kind {
    fn code(self) -> u8 {
        match self {
            Kind::Manifest => 1,
            Kind::Rom => 2,
            Kind::Cover => 3,
            Kind::Asset => 4,
            Kind::Config => 5,
        }
    }

    fn from_code(c: u8) -> Option<Self> {
        Some(match c {
            1 => Kind::Manifest,
            2 => Kind::Rom,
            3 => Kind::Cover,
            4 => Kind::Asset,
            5 => Kind::Config,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Compression {
    None,
    Zstd,
}

/// Uma entrada do índice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub kind: Kind,
    /// Nome do asset (`manual/001.jpg`); vazio nos outros tipos.
    pub name: String,
    pub compression: Compression,
    offset: u64,
    stored_len: u64,
    /// Tamanho do conteúdo descomprimido.
    pub raw_len: u64,
    crc32: u32,
}

/// O que o Pi usa do `manifest.json`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Manifest {
    /// Nome do jogo (`Aladdin (USA)`).
    pub title: String,
    /// Nome do arquivo de onde a ROM veio (`Aladdin (USA).sfc`): a
    /// extensão diz o console.
    pub rom_name: String,
}

/// Um `.sixt` aberto: só o índice em memória.
#[derive(Debug, Clone)]
pub struct Sixt {
    path: PathBuf,
    entries: Vec<Entry>,
}

fn le16(b: &[u8]) -> u16 {
    u16::from_le_bytes([b[0], b[1]])
}
fn le32(b: &[u8]) -> u32 {
    u32::from_le_bytes([b[0], b[1], b[2], b[3]])
}
fn le64(b: &[u8]) -> u64 {
    let mut a = [0u8; 8];
    a.copy_from_slice(&b[..8]);
    u64::from_le_bytes(a)
}

/// Nome de asset seguro: relativo, sem `..`, sem barra invertida.
fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 1024
        && !name.starts_with('/')
        && !name.contains('\\')
        && !name.contains('\0')
        && name.split('/').all(|p| !p.is_empty() && p != "." && p != "..")
}

fn parse_index(idx: &[u8], file_len: u64) -> Result<Vec<Entry>, SixtError> {
    let bad = SixtError::Malformed;
    let count = le32(idx.get(..4).ok_or(bad("índice curto"))?) as usize;
    if count > MAX_ENTRIES {
        return Err(bad("blocos demais"));
    }
    let mut out = Vec::with_capacity(count);
    let mut i = 4;
    let mut total_raw: u64 = 0;
    for _ in 0..count {
        let head = idx.get(i..i + 4).ok_or(bad("índice curto"))?;
        let kind = Kind::from_code(head[0]).ok_or(bad("tipo de bloco desconhecido"))?;
        let compression = match head[1] {
            0 => Compression::None,
            1 => Compression::Zstd,
            _ => return Err(bad("compressão desconhecida")),
        };
        let name_len = le16(&head[2..4]) as usize;
        i += 4;
        let name = std::str::from_utf8(idx.get(i..i + name_len).ok_or(bad("índice curto"))?)
            .map_err(|_| bad("nome não é UTF-8"))?
            .to_string();
        i += name_len;
        let nums = idx.get(i..i + 28).ok_or(bad("índice curto"))?;
        let (offset, stored_len, raw_len) = (le64(&nums[..8]), le64(&nums[8..16]), le64(&nums[16..24]));
        let crc32 = le32(&nums[24..28]);
        i += 28;
        if kind == Kind::Asset && !valid_name(&name) {
            return Err(bad("nome de asset inválido"));
        }
        let end = offset.checked_add(stored_len).ok_or(bad("bloco fora do arquivo"))?;
        if end > file_len || stored_len > MAX_BLOCK || raw_len > MAX_BLOCK {
            return Err(bad("bloco fora do arquivo"));
        }
        total_raw = total_raw.saturating_add(raw_len);
        if total_raw > MAX_TOTAL_RAW {
            return Err(bad("conteúdo descomprimido grande demais"));
        }
        out.push(Entry { kind, name, compression, offset, stored_len, raw_len, crc32 });
    }
    Ok(out)
}

impl Sixt {
    /// Abre `path` lendo só o cabeçalho e o índice.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, SixtError> {
        let path = path.as_ref();
        let mut f = File::open(path)?;
        let file_len = f.metadata()?.len();
        let mut head = [0u8; HEADER_LEN];
        f.read_exact(&mut head).map_err(|_| SixtError::NotSixt)?;
        if head[..4] != MAGIC {
            return Err(SixtError::NotSixt);
        }
        let version = le16(&head[4..6]);
        if version > VERSION {
            return Err(SixtError::NewerVersion(version));
        }
        let index_len = le32(&head[8..12]) as usize;
        let index_crc = le32(&head[12..16]);
        if index_len > MAX_INDEX || (HEADER_LEN + index_len) as u64 > file_len {
            return Err(SixtError::Malformed("índice fora do arquivo"));
        }
        let mut idx = vec![0u8; index_len];
        f.read_exact(&mut idx)?;
        if crc32fast::hash(&idx) != index_crc {
            return Err(SixtError::Corrupt("índice".into()));
        }
        Ok(Sixt { path: path.to_path_buf(), entries: parse_index(&idx, file_len)? })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// O primeiro bloco do tipo `kind` (para os tipos sem nome).
    pub fn find(&self, kind: Kind) -> Option<&Entry> {
        self.entries.iter().find(|e| e.kind == kind)
    }

    /// O asset `name` (`box.png`, `manual/001.jpg`).
    pub fn asset(&self, name: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.kind == Kind::Asset && e.name == name)
    }

    /// Os assets cujo nome começa com `prefix` (`manual/`), em ordem de nome.
    pub fn assets_under(&self, prefix: &str) -> Vec<&Entry> {
        let mut v: Vec<_> =
            self.entries.iter().filter(|e| e.kind == Kind::Asset && e.name.starts_with(prefix)).collect();
        v.sort_by(|a, b| a.name.cmp(&b.name));
        v
    }

    /// O bloco do nome virtual `name`: um asset, ou [`CART`] para o `cover`.
    pub fn entry(&self, name: &str) -> Option<&Entry> {
        self.asset(name).or_else(|| if name == CART { self.find(Kind::Cover) } else { None })
    }

    /// O conteúdo de `entry`, descomprimido e conferido pelo CRC32.
    pub fn read(&self, entry: &Entry) -> Result<Vec<u8>, SixtError> {
        if entry.raw_len > max_raw(entry.kind) {
            return Err(SixtError::Malformed("bloco grande demais para o tipo"));
        }
        let mut f = File::open(&self.path)?;
        f.seek(SeekFrom::Start(entry.offset))?;
        let mut stored = vec![0u8; entry.stored_len as usize];
        f.read_exact(&mut stored)?;
        let raw = match entry.compression {
            Compression::None => stored,
            Compression::Zstd => {
                let mut out = Vec::with_capacity(entry.raw_len.min(INITIAL_RESERVE) as usize);
                zstd::stream::read::Decoder::new(&stored[..])?
                    .take(entry.raw_len + 1)
                    .read_to_end(&mut out)
                    .map_err(|_| SixtError::Corrupt(block_label(entry)))?;
                out
            }
        };
        if raw.len() as u64 != entry.raw_len || crc32fast::hash(&raw) != entry.crc32 {
            return Err(SixtError::Corrupt(block_label(entry)));
        }
        Ok(raw)
    }

    pub fn manifest(&self) -> Result<Manifest, SixtError> {
        let e = self.find(Kind::Manifest).ok_or(SixtError::Missing("manifest.json"))?;
        let v: serde_json::Value =
            serde_json::from_slice(&self.read(e)?).map_err(|e| SixtError::Manifest(e.to_string()))?;
        let field = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or_default().to_string();
        Ok(Manifest { title: field("title"), rom_name: field("rom_name") })
    }

    /// A ROM, pronta para o core.
    pub fn rom(&self) -> Result<Vec<u8>, SixtError> {
        let e = self.find(Kind::Rom).ok_or(SixtError::Missing("rom"))?;
        if e.raw_len > MAX_ROM {
            return Err(SixtError::Malformed("rom passa de 32 MB"));
        }
        self.read(e)
    }

    /// O caminho virtual do primeiro de `names` que existe aqui.
    pub fn first(&self, names: &[&str]) -> Option<PathBuf> {
        names.iter().find(|n| self.entry(n).is_some()).map(|n| join(&self.path, n))
    }

    /// As páginas de imagem em `manual/` (caminhos virtuais, em ordem de nome).
    pub fn manual_pages(&self) -> Vec<PathBuf> {
        self.assets_under("manual/")
            .into_iter()
            .filter(|e| crate::manual::is_page_name(&e.name))
            .map(|e| join(&self.path, &e.name))
            .collect()
    }
}

fn block_label(e: &Entry) -> String {
    match e.kind {
        Kind::Asset => e.name.clone(),
        Kind::Manifest => "manifest.json".into(),
        Kind::Rom => "rom".into(),
        Kind::Cover => "cover".into(),
        Kind::Config => "config".into(),
    }
}

/// `path` tem a extensão `.sixt`?
pub fn is_sixt(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case(EXT))
}

/// `(arquivo .sixt, nome dentro dele)` se `path` aponta para dentro de um
/// `.sixt` que existe. Para um caminho comum não toca o disco: só olha as
/// extensões dos diretórios.
pub fn split(path: &Path) -> Option<(PathBuf, String)> {
    let mut cur = path.parent();
    while let Some(dir) = cur {
        if is_sixt(dir) && dir.is_file() {
            let inner = path.strip_prefix(dir).ok()?;
            let name = inner.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/");
            return Some((dir.to_path_buf(), name));
        }
        cur = dir.parent();
    }
    None
}

/// O caminho virtual de `name` dentro de `sixt`.
pub fn join(sixt: &Path, name: &str) -> PathBuf {
    name.split('/').fold(sixt.to_path_buf(), |p, part| p.join(part))
}

/// `std::fs::read` que também lê de dentro de um `.sixt`.
pub fn read_path(path: &Path) -> std::io::Result<Vec<u8>> {
    let Some((file, name)) = split(path) else {
        return std::fs::read(path);
    };
    let s = open_cached(&file).ok_or_else(|| std::io::Error::other(format!("{} não abre", file.display())))?;
    let e = s.entry(&name).ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::NotFound, format!("{} não tem {name}", file.display()))
    })?;
    s.read(e).map_err(std::io::Error::other)
}

/// `path.is_file()` que também vale para caminhos virtuais.
pub fn exists(path: &Path) -> bool {
    match split(path) {
        Some((file, name)) => open_cached(&file).is_some_and(|s| s.entry(&name).is_some()),
        None => path.is_file(),
    }
}

/// Os índices já abertos: a lista pergunta a arte do jogo a cada quadro,
/// e reabrir o arquivo toda vez (no cartão do Pi) não tem por quê. Um
/// arquivo que não abriu fica como `None` (não tenta de novo).
fn opened() -> &'static Mutex<HashMap<PathBuf, Option<Arc<Sixt>>>> {
    static M: OnceLock<Mutex<HashMap<PathBuf, Option<Arc<Sixt>>>>> = OnceLock::new();
    M.get_or_init(Default::default)
}

/// O `.sixt` em `path`, aberto uma vez só (até [`forget`]).
pub fn open_cached(path: &Path) -> Option<Arc<Sixt>> {
    if let Some(hit) = opened().lock().ok()?.get(path) {
        return hit.clone();
    }
    // Abre fora do lock: outra thread (as capas) pode estar abrindo outro.
    let s = match Sixt::open(path) {
        Ok(s) => Some(Arc::new(s)),
        Err(e) => {
            log::warn!("{}: {e}", path.display());
            None
        }
    };
    opened().lock().ok()?.insert(path.to_path_buf(), s.clone());
    s
}

/// Esquece os índices abertos (a pasta de jogos foi lida de novo: um
/// `.sixt` pode ter sido trocado pela rede).
pub fn forget() {
    if let Ok(mut m) = opened().lock() {
        m.clear();
    }
}

/// O `.sixt` do jogo, se a ROM é um.
pub fn of_game(game: &Path) -> Option<Arc<Sixt>> {
    if is_sixt(game) {
        open_cached(game)
    } else {
        None
    }
}

/// Monta um `.sixt` (o SixteeN é quem monta os de verdade; aqui serve aos
/// testes e a ferramentas).
pub struct Builder {
    title: String,
    rom_name: String,
    rom: Vec<u8>,
    cover: Option<Vec<u8>>,
    assets: Vec<(String, Vec<u8>)>,
}

impl Builder {
    pub fn new(rom: &[u8], rom_name: &str) -> Self {
        let title = Path::new(rom_name).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        Builder { title, rom_name: rom_name.to_string(), rom: rom.to_vec(), cover: None, assets: Vec::new() }
    }

    /// A arte do cartucho, em PNG.
    pub fn cover(&mut self, png: Vec<u8>) -> &mut Self {
        self.cover = Some(png);
        self
    }

    /// Acrescenta (ou troca) o asset `name`.
    pub fn asset(&mut self, name: &str, bytes: Vec<u8>) -> Result<&mut Self, SixtError> {
        if !valid_name(name) {
            return Err(SixtError::Malformed("nome de asset inválido"));
        }
        self.assets.retain(|(n, _)| n != name);
        self.assets.push((name.to_string(), bytes));
        Ok(self)
    }

    /// O arquivo inteiro.
    pub fn build(&self) -> Result<Vec<u8>, SixtError> {
        let manifest = serde_json::to_vec_pretty(&serde_json::json!({
            "title": self.title,
            "rom_name": self.rom_name,
            "rom_sha1": "",
            "rom_crc32": format!("{:08x}", crc32fast::hash(&self.rom)),
            "rom_size": self.rom.len(),
        }))
        .map_err(|e| SixtError::Manifest(e.to_string()))?;
        let mut blocks: Vec<(Kind, &str, &[u8], bool)> =
            vec![(Kind::Manifest, "", &manifest, true), (Kind::Rom, "", &self.rom, true)];
        if let Some(c) = &self.cover {
            blocks.push((Kind::Cover, "", c, false));
        }
        let mut assets: Vec<_> = self.assets.iter().collect();
        assets.sort_by(|a, b| a.0.cmp(&b.0));
        for (name, bytes) in assets {
            blocks.push((Kind::Asset, name, bytes, true));
        }
        // Só comprime o que encolhe pelo menos 5% (PNG/JPEG quase não encolhem).
        let mut stored = Vec::new();
        for (kind, name, raw, try_zstd) in blocks {
            let mut pick = (Compression::None, raw.to_vec());
            if try_zstd {
                let z = zstd::bulk::compress(raw, ZSTD_LEVEL)?;
                if (z.len() as f64) < raw.len() as f64 * 0.95 {
                    pick = (Compression::Zstd, z);
                }
            }
            stored.push((kind, name, pick.0, pick.1, raw));
        }
        let index_len = 4 + stored.iter().map(|(_, n, ..)| 4 + n.len() + 28).sum::<usize>();
        let mut offset = (HEADER_LEN + index_len) as u64;
        let mut idx = Vec::with_capacity(index_len);
        idx.extend_from_slice(&(stored.len() as u32).to_le_bytes());
        for (kind, name, comp, data, raw) in &stored {
            idx.push(kind.code());
            idx.push(match comp {
                Compression::None => 0,
                Compression::Zstd => 1,
            });
            idx.extend_from_slice(&(name.len() as u16).to_le_bytes());
            idx.extend_from_slice(name.as_bytes());
            idx.extend_from_slice(&offset.to_le_bytes());
            idx.extend_from_slice(&(data.len() as u64).to_le_bytes());
            idx.extend_from_slice(&(raw.len() as u64).to_le_bytes());
            idx.extend_from_slice(&crc32fast::hash(raw).to_le_bytes());
            offset += data.len() as u64;
        }
        let mut out = Vec::with_capacity(offset as usize);
        out.extend_from_slice(&MAGIC);
        out.extend_from_slice(&VERSION.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&(index_len as u32).to_le_bytes());
        out.extend_from_slice(&crc32fast::hash(&idx).to_le_bytes());
        out.extend_from_slice(&idx);
        for (_, _, _, data, _) in &stored {
            out.extend_from_slice(data);
        }
        Ok(out)
    }

    pub fn write(&self, path: &Path) -> Result<(), SixtError> {
        std::fs::write(path, self.build()?)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rom() -> Vec<u8> {
        (0..0x10000u32).map(|i| (i.wrapping_mul(2654435761) >> 24) as u8 ^ (i as u8 & 3)).collect()
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("retroplay-sixt-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn sample() -> Builder {
        let mut b = Builder::new(&rom(), "Game (USA).sfc");
        b.cover(b"\x89PNG fake cart".to_vec());
        b.asset("box.png", b"caixa".to_vec()).unwrap();
        b.asset("manual/002.jpg", b"pg2".to_vec()).unwrap();
        b.asset("manual/001.jpg", b"pg1".to_vec()).unwrap();
        b.asset("manual/notas.txt", b"x".to_vec()).unwrap();
        b.asset("cheats.txt", "texto ".repeat(200).into_bytes()).unwrap();
        b
    }

    #[test]
    fn build_open_and_read_every_block() {
        let dir = tmp("roundtrip");
        let path = dir.join("Game (USA).sixt");
        sample().write(&path).unwrap();
        let s = Sixt::open(&path).unwrap();
        let m = s.manifest().unwrap();
        assert_eq!((m.title.as_str(), m.rom_name.as_str()), ("Game (USA)", "Game (USA).sfc"));
        assert_eq!(s.rom().unwrap(), rom());
        assert_eq!(s.read(s.entry(CART).unwrap()).unwrap(), b"\x89PNG fake cart");
        assert_eq!(s.read(s.asset("box.png").unwrap()).unwrap(), b"caixa");
        assert_eq!(s.asset("cheats.txt").unwrap().compression, Compression::Zstd);
        assert_eq!(s.asset("box.png").unwrap().compression, Compression::None);
        assert_eq!(s.manual_pages(), [path.join("manual/001.jpg"), path.join("manual/002.jpg")]);
        assert_eq!(s.first(&["box.jpg", "box.png"]), Some(path.join("box.png")));
        assert!(s.first(&["logo.png"]).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn virtual_paths_read_blocks_and_fall_back_to_files() {
        let dir = tmp("virtual");
        let file = dir.join("Game (USA).sixt");
        sample().write(&file).unwrap();
        assert_eq!(read_path(&file.join("box.png")).unwrap(), b"caixa");
        assert_eq!(read_path(&file.join(CART)).unwrap(), b"\x89PNG fake cart");
        assert_eq!(read_path(&file.join("manual").join("001.jpg")).unwrap(), b"pg1");
        assert!(read_path(&file.join("nada.png")).is_err());
        assert!(exists(&file.join("box.png")));
        assert!(!exists(&file.join("nada.png")));
        assert_eq!(split(&file.join("manual/001.jpg")), Some((file.clone(), "manual/001.jpg".into())));
        std::fs::write(dir.join("solto.png"), b"disco").unwrap();
        assert_eq!(read_path(&dir.join("solto.png")).unwrap(), b"disco");
        assert!(split(&dir.join("solto.png")).is_none());
        assert!(exists(&dir.join("solto.png")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn corruption_is_caught_where_it_happens() {
        let dir = tmp("corrupt");
        let bytes = sample().build().unwrap();
        let path = dir.join("g.sixt");
        std::fs::write(&path, &bytes).unwrap();
        let box_png = Sixt::open(&path).unwrap().asset("box.png").unwrap().clone();
        let mut bad = bytes.clone();
        bad[box_png.offset as usize] ^= 0xFF;
        std::fs::write(&path, &bad).unwrap();
        let s = Sixt::open(&path).unwrap();
        assert!(matches!(s.read(s.asset("box.png").unwrap()), Err(SixtError::Corrupt(_))));
        assert_eq!(s.rom().unwrap(), rom(), "os outros blocos seguem bons");

        let mut bad = bytes.clone();
        bad[HEADER_LEN + 6] ^= 0xFF;
        std::fs::write(&path, &bad).unwrap();
        assert!(matches!(Sixt::open(&path), Err(SixtError::Corrupt(_))));

        std::fs::write(&path, b"PK\x03\x04 um zip").unwrap();
        assert!(matches!(Sixt::open(&path), Err(SixtError::NotSixt)));
        let mut future = bytes.clone();
        future[4] = 9;
        std::fs::write(&path, &future).unwrap();
        assert!(matches!(Sixt::open(&path), Err(SixtError::NewerVersion(9))));
        std::fs::write(&path, &bytes[..bytes.len() - 10]).unwrap();
        assert!(matches!(Sixt::open(&path), Err(SixtError::Malformed(_))));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn asset_names_cannot_escape() {
        let mut b = Builder::new(&rom(), "g.sfc");
        for bad in ["", "/etc/x", "../x", "a/../../x", "a\\b", "a//b", "./a"] {
            assert!(b.asset(bad, vec![]).is_err(), "{bad:?}");
        }
        assert!(b.asset("manual/001.jpg", vec![]).is_ok());
    }
}
