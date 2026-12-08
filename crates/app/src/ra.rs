//! RetroAchievements pelo `rc_client` do rcheevos (`retroplay_ra::client`),
//! a integração que o RetroAchievements pede aos emuladores: login (a senha
//! troca por um token e não fica gravada), carga do jogo pelo hash da ROM,
//! avaliação a cada quadro com a memória mapeada pelo `rc_libretro`,
//! desbloqueio com reenvio, leaderboards, rich presence e o ping da sessão.
//! Aqui ficam o HTTP (ureq), a conta, o hash das ROMs e os ícones.
//!
//! Hardcore sempre (não há save state, rewind nem cheats). O servidor só
//! aceita hardcore de emuladores do registro oficial: enquanto o
//! SixteeN Pi não estiver lá, ele grava os desbloqueios como softcore.
//! O User-Agent identifica o app, o core e o rcheevos, como o RA pede.

use std::io::Read;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use retroplay_domain::Console;
use retroplay_ra::client::{Client, Event, Http, HttpRequest, HttpResponse};

static DIR: OnceLock<PathBuf> = OnceLock::new();

/// Onde ficam a conta, o cache dos jogos, os ícones e a fila de envio
/// (`~/retroplay/retroachievements` no Pi). Chamado uma vez ao ligar.
pub fn set_dir(dir: PathBuf) {
    let _ = DIR.set(dir);
}

fn dir() -> PathBuf {
    DIR.get().cloned().unwrap_or_else(|| PathBuf::from("retroachievements"))
}

/// Grava num temporário e renomeia: faltar energia no meio nunca deixa um
/// arquivo pela metade.
fn write_atomic(path: &std::path::Path, bytes: impl AsRef<[u8]>) -> std::io::Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

/// Um ícone de conquista de verdade: PNG que abre e tem no máximo 512 px.
fn badge_fits(bytes: &[u8]) -> bool {
    image::load_from_memory(bytes).is_ok_and(|i| i.width() <= 512 && i.height() <= 512)
}

pub const API_BASE: &str = "https://retroachievements.org";

/// Identifies the app to the RA server in every call (third-party clients
/// are welcome as long as they name themselves).
static CORE_AGENT: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// O core do jogo aberto, para o User-Agent (`snes9x_libretro/1.62.3`):
/// o RetroAchievements pede o core quando o emulador tem vários.
pub fn set_core(name: &str, version: &str) {
    let name: String = name.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-').collect::<String>().to_lowercase();
    let version: String = version.chars().map(|c| if c.is_ascii_graphic() { c } else { '_' }).collect();
    if let Ok(mut c) = CORE_AGENT.lock() {
        *c = if name.is_empty() { String::new() } else { format!("{name}_libretro/{version}") };
    }
}

/// O User-Agent no formato que o RetroAchievements pede:
/// `SixteeN-Pi/1.8.0 (Linux) pcsx_rearmed_libretro/r26 rcheevos/12.5.0`.
fn user_agent() -> String {
    static CLAUSE: OnceLock<String> = OnceLock::new();
    let clause = CLAUSE.get_or_init(retroplay_ra::client::user_agent_clause);
    let os = if cfg!(target_os = "linux") { "Linux" } else if cfg!(target_os = "macos") { "macOS" } else { "Other" };
    let core = CORE_AGENT.lock().map(|c| c.clone()).unwrap_or_default();
    [format!("SixteeN-Pi/{} ({os})", env!("CARGO_PKG_VERSION")), core, clause.clone()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(5))
        .timeout(Duration::from_secs(15))
        .build()
}

/// Teto do corpo de uma resposta: as reais ficam em dezenas de KB, e um
/// servidor com bug (ou hostil) não pode encher a memória.
const MAX_BODY_BYTES: u64 = 8 << 20;

/// O HTTP do `rc_client`: o pedido que ele monta, com o nosso User-Agent.
/// Status negativo = não chegou ao servidor (ele reenvia o que der).
fn http() -> Http {
    Arc::new(|req: &HttpRequest| {
        let ua = user_agent();
        let r = match &req.post_data {
            Some(body) => agent()
                .post(&req.url)
                .set("User-Agent", &ua)
                .set("Content-Type", req.content_type.as_deref().unwrap_or("application/x-www-form-urlencoded"))
                .send_string(body),
            None => agent().get(&req.url).set("User-Agent", &ua).call(),
        };
        let resp = match r {
            Ok(resp) | Err(ureq::Error::Status(_, resp)) => resp,
            Err(e) => {
                log::warn!("ra: rede: {e}");
                return HttpResponse { status: -1, body: Vec::new() };
            }
        };
        let status = resp.status() as i32;
        let mut body = Vec::new();
        if resp.into_reader().take(MAX_BODY_BYTES).read_to_end(&mut body).is_err() {
            return HttpResponse { status: -1, body: Vec::new() };
        }
        HttpResponse { status, body }
    })
}

/// A conta conectada: o usuário, o token do login (a senha não fica
/// gravada) e os pontos, para a tela de configurações.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Account {
    pub user: String,
    pub token: String,
    #[serde(default)]
    pub points: i64,
}

fn account_path() -> PathBuf {
    dir().join("account.json")
}

/// A conta gravada, se houver.
pub fn load_account() -> Option<Account> {
    let text = std::fs::read_to_string(account_path()).ok()?;
    serde_json::from_str::<Account>(&text).ok().filter(|a| !a.user.is_empty() && !a.token.is_empty())
}

pub fn save_account(a: &Account) -> Result<(), String> {
    let text = serde_json::to_string(a).map_err(|e| e.to_string())?;
    write_atomic(&account_path(), text).map_err(|e| format!("conta: {e}"))
}

/// Sair da conta: apaga o token.
pub fn clear_account() {
    let _ = std::fs::remove_file(account_path());
}

/// Entra com usuário e senha pelo `rc_client`: a senha vira um token de
/// longa duração e é esquecida. Bloqueia (roda na thread da rede).
pub fn login(user: &str, password: &str) -> Result<Account, String> {
    if user.trim().is_empty() || password.is_empty() {
        return Err("preencha usuário e senha".into());
    }
    let client = Client::new(http()).ok_or("rcheevos não abriu")?;
    client.login_password(user.trim(), password);
    let until = Instant::now() + Duration::from_secs(40);
    while Instant::now() < until {
        for e in client.pump() {
            if let Event::Login(r) = e {
                r?;
                let u = client.user().ok_or("login sem usuário")?;
                return Ok(Account { user: u.username, token: u.token, points: u.score as i64 });
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Err("rede: o servidor não respondeu".into())
}

/// O hash do RetroAchievements da ROM em `path`: no PSX, o `rhash` de
/// disco do rcheevos (CHD); nos cartuchos, o MD5 da ROM (de dentro do zip)
/// pelas regras do RA (`rom_hash`).
pub fn hash_rom(path: &std::path::Path, console: Console) -> Result<String, String> {
    if console == Console::Psx {
        return retroplay_ra::hash::psx_disc_hash(path);
    }
    let (_, data) = crate::player::read_rom(path, console).map_err(|e| format!("{e:#}"))?;
    Ok(rom_hash(console, &data))
}

/// O MD5 de uma ROM de cartucho como o RetroAchievements calcula: SNES sem
/// o cabeçalho de copiadora (512 bytes, quando o tamanho sobra 512 de um
/// múltiplo de 8 KB — a regra do SixteeN), NES sem o cabeçalho iNES (16
/// bytes, "NES\x1a"), Mega Drive o arquivo inteiro.
pub fn rom_hash(console: Console, rom: &[u8]) -> String {
    let body = match console {
        Console::Snes if rom.len() % 0x2000 == 512 => &rom[512..],
        Console::Nes if rom.len() > 16 && rom.starts_with(b"NES\x1a") => &rom[16..],
        _ => rom,
    };
    use md5::Digest;
    let mut h = md5::Md5::new();
    h.update(body);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}


/// O id de console do RA para o sistema do SixteeN Pi.
pub fn console_id(console: Console) -> u32 {
    use retroplay_ra::client::console;
    match console {
        Console::Snes => console::SNES,
        Console::Nes => console::NES,
        Console::Genesis => console::MEGA_DRIVE,
        Console::Psx => console::PLAYSTATION,
        Console::Gb => console::GAME_BOY,
    }
}

/// Calcula o hash numa thread (o do disco do PSX lê o CHD e demora).
pub fn hash_in_background(rom: &std::path::Path, console: Console) -> std::sync::mpsc::Receiver<Result<String, String>> {
    let (tx, rx) = std::sync::mpsc::channel();
    let rom = rom.to_path_buf();
    std::thread::spawn(move || {
        let _ = tx.send(hash_rom(&rom, console));
    });
    rx
}

/// Uma conquista para o painel: o que ela é e se já foi ganha.
#[derive(Debug, Clone)]
pub struct Badge {
    pub name: String,
    pub earned: bool,
}

/// A sessão do jogo aberto: o `rc_client` com a conta e o jogo, na thread
/// do jogo. Criada quando o hash fica pronto.
pub struct Play {
    client: Client,
    /// O jogo carregou no servidor (antes disso não há o que avaliar).
    pub ready: bool,
}

impl Play {
    /// Abre a sessão: mapeia a memória do core (`memory`: SAVE_RAM, RTC,
    /// SYSTEM_RAM e VIDEO_RAM, como o core devolve), entra com o token e
    /// pede o jogo. `hardcore` = nenhuma opção proibida no core.
    ///
    /// # Safety
    /// Os ponteiros de `memory` têm de valer enquanto a `Play` existir (o
    /// libretro garante isso depois do `retro_load_game`).
    pub unsafe fn start(account: &Account, hash: &str, console: Console, memory: [(*mut u8, usize); 4], hardcore: bool) -> Option<Play> {
        let mapped = unsafe { retroplay_ra::client::memory_init(console_id(console), memory) };
        log::info!("ra: {mapped} bytes de memória mapeados");
        let client = Client::new(http())?;
        client.set_hardcore(hardcore);
        client.login_token(&account.user, &account.token);
        client.load_game(hash);
        Some(Play { client, ready: false })
    }

    /// Entrega as respostas do servidor e devolve os eventos.
    pub fn pump(&mut self) -> Vec<Event> {
        let evs = self.client.pump();
        for e in &evs {
            match e {
                Event::Login(Err(m)) => log::warn!("ra: login com o token: {m}"),
                Event::GameLoaded(Ok(())) => self.ready = true,
                Event::GameLoaded(Err(m)) => log::warn!("ra: jogo: {m}"),
                Event::ServerError(m) => log::warn!("ra: servidor: {m}"),
                Event::Disconnected => log::warn!("ra: sem rede; os desbloqueios ficam pendentes"),
                Event::Reconnected => log::info!("ra: pendentes enviados"),
                _ => {}
            }
        }
        evs
    }

    pub fn do_frame(&self) {
        if self.ready {
            self.client.do_frame();
        }
    }

    /// Sem quadros (pausado): segue o ping e os reenvios.
    pub fn idle(&self) {
        self.client.idle();
    }

    pub fn reset(&self) {
        self.client.reset();
    }

    pub fn hardcore(&self) -> bool {
        self.client.hardcore()
    }

    /// Pode pausar agora? Em hardcore o rcheevos limita pausas seguidas.
    pub fn can_pause(&self) -> bool {
        !self.ready || self.client.can_pause().is_ok()
    }

    pub fn game(&self) -> Option<retroplay_ra::client::Game> {
        self.client.game()
    }

    /// Ganhas, total, pontos ganhos e pontos no total.
    pub fn summary(&self) -> (usize, usize, u32, u32) {
        self.client
            .game()
            .map(|g| (g.unlocked as usize, g.total as usize, g.points_unlocked, g.points_total))
            .unwrap_or_default()
    }

    pub fn badges(&self) -> Vec<Badge> {
        self.client.achievements().into_iter().map(|a| Badge { name: a.badge, earned: a.unlocked }).collect()
    }

    pub fn rich_presence(&self) -> Option<String> {
        self.client.rich_presence()
    }
}

impl Drop for Play {
    fn drop(&mut self) {
        retroplay_ra::client::memory_destroy();
    }
}

/// Baixa numa thread os ícones (ganho e bloqueado) que faltam no cache;
/// avisa quando terminar.
pub fn fetch_badges(names: Vec<String>) -> std::sync::mpsc::Receiver<()> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for name in names {
            download_badge(&name);
            download_badge(&format!("{name}_lock"));
        }
        let _ = tx.send(());
    });
    rx
}

// ---- badges ----------------------------------------------------------

/// Nome de badge como veio do servidor, reduzido ao conjunto inofensivo
/// `[A-Za-z0-9_.-]` — o `BadgeName` do RetroAchievements alimenta tanto a
/// URL quanto o nome de arquivo do cache, e um valor hostil (`../..`)
/// não pode escapar do diretório de badges.
fn sanitize_badge_name(name: &str) -> Option<String> {
    let clean: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let clean = clean.replace("..", "_");
    (!clean.is_empty()).then_some(clean)
}

/// Where a downloaded badge lives — `retroachievements/ra-cache/badges/<name>.png`.
pub fn badge_path(name: &str) -> Option<std::path::PathBuf> {
    let name = sanitize_badge_name(name)?;
    let p = dir()
        .join("ra-cache")
        .join("badges")
        .join(format!("{name}.png"));
    p.is_file().then_some(p)
}

/// Download a badge PNG once; later calls read the cache. Returns the path.
pub fn download_badge(name: &str) -> Option<std::path::PathBuf> {
    if name.is_empty() {
        return None;
    }
    if let Some(p) = badge_path(name) {
        return Some(p);
    }
    // O nome vem do servidor: sanitizado já para a URL, não só para o
    // arquivo do cache.
    let name = sanitize_badge_name(name)?;
    let resp = agent()
        .get(&format!("{API_BASE}/Badge/{name}.png"))
        .set("User-Agent", &user_agent())
        .call()
        .ok()?;
    // Badges são PNGs de poucos KB — um corpo gigante é coisa errada.
    let mut bytes = Vec::new();
    resp.into_reader()
        .take(2 * 1024 * 1024)
        .read_to_end(&mut bytes)
        .ok()?;
    // Um badge que declara dimensões absurdas nem entra no cache.
    if !badge_fits(&bytes) {
        log::warn!("ra: badge {name} recusado (não é uma imagem de até 512 px)");
        return None;
    }
    let dir = dir()
        .join("ra-cache")
        .join("badges");
    std::fs::create_dir_all(&dir).ok()?;
    let path = dir.join(format!("{name}.png"));
    write_atomic(&path, &bytes).ok()?;
    Some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rom_hash_follows_the_ra_rules() {
        // SNES: o cabeçalho de copiadora (512 bytes) sai; sem ele, igual.
        let body = vec![7u8; 0x2000];
        let mut with_header = vec![0u8; 512];
        with_header.extend_from_slice(&body);
        assert_eq!(rom_hash(Console::Snes, &with_header), rom_hash(Console::Snes, &body));
        // NES: o cabeçalho iNES sai.
        let mut nes = b"NES\x1a".to_vec();
        nes.extend_from_slice(&[0u8; 12]);
        nes.extend_from_slice(&[1, 2, 3]);
        assert_eq!(rom_hash(Console::Nes, &nes), rom_hash(Console::Genesis, &[1, 2, 3]));
        // MD5 de verdade (de "abc").
        assert_eq!(rom_hash(Console::Genesis, b"abc"), "900150983cd24fb0d6963f7d28e17f72");
    }

    #[test]
    fn user_agent_names_app_and_rcheevos() {
        set_core("snes9x", "1.62.3");
        let ua = user_agent();
        assert!(ua.starts_with("SixteeN-Pi/"), "{ua}");
        assert!(ua.contains("snes9x_libretro/1.62.3") && ua.contains("rcheevos/"), "{ua}");
    }

    #[test]
    fn badge_names_cannot_escape_the_cache() {
        assert_eq!(sanitize_badge_name("../../etc").as_deref(), Some("____etc"));
        assert_eq!(sanitize_badge_name("12345_lock").as_deref(), Some("12345_lock"));
        assert!(sanitize_badge_name("").is_none());
    }

    /// Rede de verdade: `cargo test -p retroplay-app ra:: -- --ignored`.
    #[test]
    #[ignore]
    fn login_with_a_bad_account_is_refused_by_the_real_api() {
        let e = login("sixteen-pi-usuario-que-nao-existe", "senha-errada").unwrap_err();
        assert!(!e.starts_with("rede"), "falha de rede em vez de recusa: {e}");
        eprintln!("recusa do servidor: {e}");
    }
}
