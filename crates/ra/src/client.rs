//! O `rc_client` do rcheevos, a integração que o RetroAchievements pede aos
//! emuladores: login, identificação e carga do jogo, avaliação das
//! conquistas a cada quadro, desbloqueio (com reenvio enquanto o jogo roda),
//! leaderboards, rich presence e o ping da sessão.
//!
//! Tudo roda na thread de quem chama: o HTTP sai numa thread por pedido (a
//! função `Http` que o app passa) e a resposta espera numa fila até o próximo
//! [`Client::pump`], que a entrega ao rc_client e devolve os eventos. Assim
//! nenhuma chamada do rcheevos acontece fora da thread do jogo.
//!
//! As structs do C não são espelhadas aqui: a ponte (`client_shim.c`) passa
//! só números e strings.

use std::cell::RefCell;
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

/// Opaco: `rc_client_t` do `rc_client.h`.
#[repr(C)]
pub struct RcClient {
    _p: [u8; 0],
}

/// Um pedido ao servidor, montado pelo rcheevos.
#[derive(Debug, Clone)]
pub struct HttpRequest {
    pub url: String,
    /// `None` = GET.
    pub post_data: Option<String>,
    pub content_type: Option<String>,
}

/// A resposta. `status` negativo = não chegou ao servidor (o rc_client
/// reenvia o que pode ser reenviado, como os desbloqueios).
#[derive(Debug, Clone)]
pub struct HttpResponse {
    pub status: i32,
    pub body: Vec<u8>,
}

/// Quem faz o HTTP (bloqueante; roda numa thread própria por pedido).
pub type Http = Arc<dyn Fn(&HttpRequest) -> HttpResponse + Send + Sync>;

/// O que aconteceu desde o último [`Client::pump`].
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// O login terminou (`Err` com a mensagem do servidor ou da rede).
    Login(Result<(), String>),
    /// A carga do jogo terminou.
    GameLoaded(Result<(), String>),
    /// Conquista ganha (já a caminho do servidor).
    Unlock { id: u32, title: String, description: String, badge: String, points: u32 },
    LeaderboardStarted { id: u32, title: String, description: String },
    LeaderboardFailed { id: u32, title: String },
    LeaderboardSubmitted { id: u32, title: String, score: String },
    /// O placar depois de um envio: o resultado, o melhor, a posição e de quantos.
    Scoreboard { score: String, best: String, rank: u32, entries: u32 },
    /// O contador de uma leaderboard em andamento (tempo, pontos...).
    TrackerShow { id: u32, display: String },
    TrackerUpdate { id: u32, display: String },
    TrackerHide { id: u32 },
    /// Conquista "desafio" armada: mostrar o ícone enquanto valer.
    ChallengeShow { id: u32, title: String, badge: String },
    ChallengeHide { id: u32 },
    /// Progresso de uma conquista medida ("50/100").
    Progress { id: u32, title: String, badge: String, display: String },
    ProgressHide,
    /// O rc_client pede um reset do jogo (ao ligar o hardcore no meio).
    Reset,
    /// Todas as conquistas do jogo ganhas.
    GameCompleted,
    /// O servidor recusou algo e não vai tentar de novo.
    ServerError(String),
    /// Um desbloqueio não chegou: fica pendente e é reenviado.
    Disconnected,
    /// Os pendentes chegaram.
    Reconnected,
}

/// A conta depois do login.
#[derive(Debug, Clone, PartialEq)]
pub struct User {
    pub username: String,
    pub display_name: String,
    pub token: String,
    pub score: u32,
    pub score_softcore: u32,
}

/// O jogo carregado e o quanto dele o jogador já tem.
#[derive(Debug, Clone, PartialEq)]
pub struct Game {
    pub id: u32,
    pub console_id: u32,
    pub title: String,
    pub badge: String,
    pub total: u32,
    pub unlocked: u32,
    pub points_total: u32,
    pub points_unlocked: u32,
}

/// Uma conquista oficial do jogo carregado.
#[derive(Debug, Clone, PartialEq)]
pub struct Achievement {
    pub id: u32,
    pub title: String,
    pub description: String,
    pub badge: String,
    pub points: u32,
    pub unlocked: bool,
    /// "50/100" nas conquistas medidas; vazio nas outras.
    pub progress: String,
}

// --- FFI --------------------------------------------------------------------

#[repr(C)]
struct RpEvent {
    kind: c_int,
    id: u32,
    title: *const c_char,
    description: *const c_char,
    badge: *const c_char,
    points: u32,
    display: *const c_char,
    best: *const c_char,
    rank: u32,
    entries: u32,
    error: *const c_char,
}

#[repr(C)]
struct RpUser {
    username: *const c_char,
    display_name: *const c_char,
    token: *const c_char,
    score: u32,
    score_softcore: u32,
}

#[repr(C)]
struct RpGame {
    id: u32,
    console_id: u32,
    title: *const c_char,
    badge: *const c_char,
    num_core: u32,
    num_unlocked: u32,
    points_core: u32,
    points_unlocked: u32,
}

type AchievementCb = unsafe extern "C" fn(
    ud: *mut c_void,
    id: u32,
    title: *const c_char,
    description: *const c_char,
    badge: *const c_char,
    points: u32,
    unlocked: c_int,
    progress: *const c_char,
);

extern "C" {
    fn rp_create(userdata: *mut c_void) -> *mut RcClient;
    fn rp_login_password(c: *mut RcClient, user: *const c_char, password: *const c_char);
    fn rp_login_token(c: *mut RcClient, user: *const c_char, token: *const c_char);
    fn rp_load_game(c: *mut RcClient, hash: *const c_char);
    fn rp_user(c: *mut RcClient, out: *mut RpUser) -> c_int;
    fn rp_game(c: *mut RcClient, out: *mut RpGame) -> c_int;
    fn rp_achievements(c: *mut RcClient, cb: AchievementCb, ud: *mut c_void);
    fn rp_has_leaderboards(c: *mut RcClient) -> c_int;
    fn rp_rich_presence(c: *mut RcClient, buffer: *mut c_char, size: usize) -> usize;
    fn rp_can_pause(c: *mut RcClient, frames_remaining: *mut u32) -> c_int;
    fn rp_user_agent_clause(c: *mut RcClient, buffer: *mut c_char, size: usize) -> usize;
    fn rp_deliver(callback: *mut c_void, callback_data: *mut c_void, body: *const c_char, len: usize, status: c_int);
    fn rp_memory_init(console_id: u32, data: *const *mut u8, size: *const usize) -> u32;
    fn rp_memory_destroy();
    fn rp_setting_allowed(library: *const c_char, console_id: u32, key: *const c_char, value: *const c_char) -> c_int;
    fn rp_system_allowed(library: *const c_char, console_id: u32) -> c_int;

    fn rc_client_destroy(c: *mut RcClient);
    fn rc_client_get_userdata(c: *const RcClient) -> *mut c_void;
    fn rc_client_set_hardcore_enabled(c: *mut RcClient, enabled: c_int);
    fn rc_client_get_hardcore_enabled(c: *const RcClient) -> c_int;
    fn rc_client_do_frame(c: *mut RcClient);
    fn rc_client_idle(c: *mut RcClient);
    fn rc_client_reset(c: *mut RcClient);
    fn rc_client_unload_game(c: *mut RcClient);
}

/// `RC_CLIENT_EVENT_*` (`rc_client.h`).
mod ev {
    pub const ACHIEVEMENT_TRIGGERED: i32 = 1;
    pub const LEADERBOARD_STARTED: i32 = 2;
    pub const LEADERBOARD_FAILED: i32 = 3;
    pub const LEADERBOARD_SUBMITTED: i32 = 4;
    pub const CHALLENGE_SHOW: i32 = 5;
    pub const CHALLENGE_HIDE: i32 = 6;
    pub const PROGRESS_SHOW: i32 = 7;
    pub const PROGRESS_HIDE: i32 = 8;
    pub const PROGRESS_UPDATE: i32 = 9;
    pub const TRACKER_SHOW: i32 = 10;
    pub const TRACKER_HIDE: i32 = 11;
    pub const TRACKER_UPDATE: i32 = 12;
    pub const SCOREBOARD: i32 = 13;
    pub const RESET: i32 = 14;
    pub const GAME_COMPLETED: i32 = 15;
    pub const SERVER_ERROR: i32 = 16;
    pub const DISCONNECTED: i32 = 17;
    pub const RECONNECTED: i32 = 18;
}

fn text(p: *const c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    // SAFETY: o rcheevos só passa strings terminadas em NUL, vivas durante a chamada.
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

fn cstring(s: &str) -> CString {
    CString::new(s.replace('\0', "")).unwrap_or_default()
}

/// Uma resposta do HTTP esperando o próximo `pump`. Os ponteiros são do
/// rcheevos e só voltam para ele, na thread do cliente.
struct Reply {
    callback: *mut c_void,
    callback_data: *mut c_void,
    resp: HttpResponse,
}
// SAFETY: os ponteiros só atravessam a fila; quem os usa é o `pump`, na
// thread que dona do cliente.
unsafe impl Send for Reply {}

struct Inner {
    http: Http,
    tx: Sender<Reply>,
    rx: Receiver<Reply>,
    events: RefCell<Vec<Event>>,
}

fn inner<'a>(c: *mut RcClient) -> Option<&'a Inner> {
    // SAFETY: o userdata é o `Box<Inner>` do `Client`, que vive mais que o
    // `rc_client_t` (o Drop destrói o cliente antes da caixa).
    unsafe { (rc_client_get_userdata(c) as *const Inner).as_ref() }
}

#[no_mangle]
extern "C" fn rp_rust_server_call(
    c: *mut RcClient,
    url: *const c_char,
    post_data: *const c_char,
    content_type: *const c_char,
    callback: *mut c_void,
    callback_data: *mut c_void,
) {
    let Some(inner) = inner(c) else { return };
    let req = HttpRequest {
        url: text(url),
        post_data: (!post_data.is_null()).then(|| text(post_data)),
        content_type: (!content_type.is_null()).then(|| text(content_type)),
    };
    let http = inner.http.clone();
    let tx = inner.tx.clone();
    let reply = Reply { callback, callback_data, resp: HttpResponse { status: -1, body: Vec::new() } };
    std::thread::spawn(move || {
        // A caixa inteira entra na closure (não os campos soltos, que não são Send).
        let mut reply = reply;
        reply.resp = http(&req);
        let _ = tx.send(reply);
    });
}

#[no_mangle]
extern "C" fn rp_rust_done(c: *mut RcClient, kind: c_int, result: c_int, error_message: *const c_char) {
    let Some(inner) = inner(c) else { return };
    let r = if result == 0 {
        Ok(())
    } else {
        let msg = text(error_message);
        Err(if msg.is_empty() { format!("erro {result}") } else { msg })
    };
    inner.events.borrow_mut().push(if kind == 0 { Event::Login(r) } else { Event::GameLoaded(r) });
}

#[no_mangle]
extern "C" fn rp_rust_log(message: *const c_char) {
    log::info!("rcheevos: {}", text(message));
}

#[no_mangle]
extern "C" fn rp_rust_event(c: *mut RcClient, e: *const RpEvent) {
    let Some(inner) = inner(c) else { return };
    // SAFETY: o shim passa um ponteiro para uma struct na pilha dele.
    let Some(e) = (unsafe { e.as_ref() }) else { return };
    let ev = match e.kind {
        ev::ACHIEVEMENT_TRIGGERED => Event::Unlock {
            id: e.id,
            title: text(e.title),
            description: text(e.description),
            badge: text(e.badge),
            points: e.points,
        },
        ev::LEADERBOARD_STARTED => Event::LeaderboardStarted { id: e.id, title: text(e.title), description: text(e.description) },
        ev::LEADERBOARD_FAILED => Event::LeaderboardFailed { id: e.id, title: text(e.title) },
        ev::LEADERBOARD_SUBMITTED => Event::LeaderboardSubmitted { id: e.id, title: text(e.title), score: text(e.display) },
        ev::SCOREBOARD => Event::Scoreboard { score: text(e.display), best: text(e.best), rank: e.rank, entries: e.entries },
        ev::TRACKER_SHOW => Event::TrackerShow { id: e.id, display: text(e.display) },
        ev::TRACKER_UPDATE => Event::TrackerUpdate { id: e.id, display: text(e.display) },
        ev::TRACKER_HIDE => Event::TrackerHide { id: e.id },
        ev::CHALLENGE_SHOW => Event::ChallengeShow { id: e.id, title: text(e.title), badge: text(e.badge) },
        ev::CHALLENGE_HIDE => Event::ChallengeHide { id: e.id },
        ev::PROGRESS_SHOW | ev::PROGRESS_UPDATE => {
            Event::Progress { id: e.id, title: text(e.title), badge: text(e.badge), display: text(e.display) }
        }
        ev::PROGRESS_HIDE => Event::ProgressHide,
        ev::RESET => Event::Reset,
        ev::GAME_COMPLETED => Event::GameCompleted,
        ev::SERVER_ERROR => Event::ServerError(text(e.error)),
        ev::DISCONNECTED => Event::Disconnected,
        ev::RECONNECTED => Event::Reconnected,
        _ => return,
    };
    inner.events.borrow_mut().push(ev);
}

unsafe extern "C" fn collect_achievement(
    ud: *mut c_void,
    id: u32,
    title: *const c_char,
    description: *const c_char,
    badge: *const c_char,
    points: u32,
    unlocked: c_int,
    progress: *const c_char,
) {
    // SAFETY: `ud` é o `Vec` que `Client::achievements` passou.
    let out = unsafe { &mut *(ud as *mut Vec<Achievement>) };
    out.push(Achievement {
        id,
        title: text(title),
        description: text(description),
        badge: text(badge),
        points,
        unlocked: unlocked != 0,
        progress: text(progress),
    });
}

// --- cliente ---------------------------------------------------------------

/// Um `rc_client`. Não é `Send`: vive e é usado numa thread só.
pub struct Client {
    raw: *mut RcClient,
    inner: Box<Inner>,
}

impl Client {
    pub fn new(http: Http) -> Option<Client> {
        let (tx, rx) = channel();
        let inner = Box::new(Inner { http, tx, rx, events: RefCell::new(Vec::new()) });
        // SAFETY: o userdata aponta para a caixa, que só sai depois do `rc_client_destroy`.
        let raw = unsafe { rp_create(&*inner as *const Inner as *mut c_void) };
        (!raw.is_null()).then_some(Client { raw, inner })
    }

    pub fn set_hardcore(&self, on: bool) {
        unsafe { rc_client_set_hardcore_enabled(self.raw, on as c_int) }
    }

    pub fn hardcore(&self) -> bool {
        unsafe { rc_client_get_hardcore_enabled(self.raw) != 0 }
    }

    /// Começa o login com a senha; o fim chega como [`Event::Login`].
    pub fn login_password(&self, user: &str, password: &str) {
        let (u, p) = (cstring(user), cstring(password));
        unsafe { rp_login_password(self.raw, u.as_ptr(), p.as_ptr()) }
    }

    /// Começa o login com o token gravado.
    pub fn login_token(&self, user: &str, token: &str) {
        let (u, t) = (cstring(user), cstring(token));
        unsafe { rp_login_token(self.raw, u.as_ptr(), t.as_ptr()) }
    }

    /// Começa a carga do jogo pelo hash (espera o login, se ainda estiver
    /// em andamento); o fim chega como [`Event::GameLoaded`].
    pub fn load_game(&self, hash: &str) {
        let h = cstring(hash);
        unsafe { rp_load_game(self.raw, h.as_ptr()) }
    }

    /// Entrega as respostas do servidor que chegaram e devolve os eventos.
    pub fn pump(&self) -> Vec<Event> {
        while let Ok(r) = self.inner.rx.try_recv() {
            // SAFETY: os ponteiros vieram do rcheevos neste cliente; o corpo
            // vive até o fim da chamada.
            unsafe {
                rp_deliver(r.callback, r.callback_data, r.resp.body.as_ptr() as *const c_char, r.resp.body.len(), r.resp.status)
            };
        }
        std::mem::take(&mut *self.inner.events.borrow_mut())
    }

    /// Avalia as conquistas, leaderboards e rich presence neste quadro.
    pub fn do_frame(&self) {
        unsafe { rc_client_do_frame(self.raw) }
    }

    /// Sem rodar quadros (pausado): mantém o ping e os reenvios.
    pub fn idle(&self) {
        unsafe { rc_client_idle(self.raw) }
    }

    /// O jogo foi reiniciado: rearma o que estava em andamento.
    pub fn reset(&self) {
        unsafe { rc_client_reset(self.raw) }
    }

    /// Pode pausar agora? Em hardcore o rc_client limita a frequência das
    /// pausas; `Err(n)` = faltam `n` quadros.
    pub fn can_pause(&self) -> Result<(), u32> {
        let mut frames = 0u32;
        if unsafe { rp_can_pause(self.raw, &mut frames) } != 0 {
            Ok(())
        } else {
            Err(frames)
        }
    }

    pub fn user(&self) -> Option<User> {
        let mut u = RpUser {
            username: std::ptr::null(),
            display_name: std::ptr::null(),
            token: std::ptr::null(),
            score: 0,
            score_softcore: 0,
        };
        (unsafe { rp_user(self.raw, &mut u) } != 0).then(|| User {
            username: text(u.username),
            display_name: text(u.display_name),
            token: text(u.token),
            score: u.score,
            score_softcore: u.score_softcore,
        })
    }

    pub fn game(&self) -> Option<Game> {
        let mut g = RpGame {
            id: 0,
            console_id: 0,
            title: std::ptr::null(),
            badge: std::ptr::null(),
            num_core: 0,
            num_unlocked: 0,
            points_core: 0,
            points_unlocked: 0,
        };
        (unsafe { rp_game(self.raw, &mut g) } != 0).then(|| Game {
            id: g.id,
            console_id: g.console_id,
            title: text(g.title),
            badge: text(g.badge),
            total: g.num_core,
            unlocked: g.num_unlocked,
            points_total: g.points_core,
            points_unlocked: g.points_unlocked,
        })
    }

    /// As conquistas oficiais do jogo carregado.
    pub fn achievements(&self) -> Vec<Achievement> {
        let mut out: Vec<Achievement> = Vec::new();
        unsafe { rp_achievements(self.raw, collect_achievement, &mut out as *mut Vec<Achievement> as *mut c_void) };
        out
    }

    pub fn has_leaderboards(&self) -> bool {
        unsafe { rp_has_leaderboards(self.raw) != 0 }
    }

    /// O texto do rich presence agora ("Fase 3 · 2 vidas"), se o jogo tiver.
    pub fn rich_presence(&self) -> Option<String> {
        let mut buf = [0 as c_char; 256];
        let n = unsafe { rp_rich_presence(self.raw, buf.as_mut_ptr(), buf.len()) };
        (n > 0).then(|| text(buf.as_ptr())).filter(|s| !s.is_empty())
    }

    /// O pedaço do User-Agent que o rcheevos pede (`rcheevos/12.5.0`).
    pub fn user_agent_clause(&self) -> String {
        let mut buf = [0 as c_char; 64];
        unsafe { rp_user_agent_clause(self.raw, buf.as_mut_ptr(), buf.len()) };
        text(buf.as_ptr())
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        unsafe {
            rc_client_unload_game(self.raw);
            rc_client_destroy(self.raw);
        }
    }
}

/// O `rc_client_get_user_agent_clause` sem um cliente aberto.
pub fn user_agent_clause() -> String {
    let http: Http = Arc::new(|_| HttpResponse { status: -1, body: Vec::new() });
    Client::new(http).map(|c| c.user_agent_clause()).unwrap_or_default()
}

/// Mapeia a memória do jogo para o console `console_id` do RA, com o que o
/// core libretro devolve para `RETRO_MEMORY_SAVE_RAM`, `RTC`, `SYSTEM_RAM` e
/// `VIDEO_RAM` (nessa ordem). Devolve os bytes mapeados (0 = nada).
///
/// # Safety
/// Os ponteiros têm de valer enquanto o jogo estiver aberto (até
/// [`memory_destroy`] ou o próximo `memory_init`): é o que o libretro
/// garante para `retro_get_memory_data` depois do `retro_load_game`.
pub unsafe fn memory_init(console_id: u32, regions: [(*mut u8, usize); 4]) -> u32 {
    let data: [*mut u8; 4] = regions.map(|r| r.0);
    let size: [usize; 4] = regions.map(|r| r.1);
    unsafe { rp_memory_init(console_id, data.as_ptr(), size.as_ptr()) }
}

pub fn memory_destroy() {
    unsafe { rp_memory_destroy() }
}

/// A opção `key = value` do core `library` (o `library_name` do libretro)
/// pode ficar ligada em hardcore?
pub fn setting_allowed(library: &str, console_id: u32, key: &str, value: &str) -> bool {
    let (l, k, v) = (cstring(library), cstring(key), cstring(value));
    unsafe { rp_setting_allowed(l.as_ptr(), console_id, k.as_ptr(), v.as_ptr()) != 0 }
}

/// O core `library` é aceito pelo RA para o console `console_id`?
pub fn system_allowed(library: &str, console_id: u32) -> bool {
    let l = cstring(library);
    unsafe { rp_system_allowed(l.as_ptr(), console_id) != 0 }
}

/// Os ids de console do RA (`rc_consoles.h`) dos sistemas do SixteeN Pi.
pub mod console {
    pub const MEGA_DRIVE: u32 = 1;
    pub const GAME_BOY: u32 = 4;
    pub const SNES: u32 = 3;
    pub const NES: u32 = 7;
    pub const PLAYSTATION: u32 = 12;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// Um servidor de mentira: responde pela URL+corpo e guarda os pedidos.
    fn fake(responses: Vec<(&'static str, &'static str)>) -> (Http, Arc<Mutex<Vec<HttpRequest>>>) {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = seen.clone();
        let http: Http = Arc::new(move |req: &HttpRequest| {
            log.lock().unwrap().push(req.clone());
            let post = req.post_data.clone().unwrap_or_default();
            for (needle, body) in &responses {
                if post.contains(needle) {
                    return HttpResponse { status: 200, body: body.as_bytes().to_vec() };
                }
            }
            HttpResponse { status: 200, body: br#"{"Success":false,"Error":"?"}"#.to_vec() }
        });
        (http, seen)
    }

    fn pump_until(c: &Client, mut done: impl FnMut(&Event) -> bool) -> Vec<Event> {
        let mut all = Vec::new();
        for _ in 0..400 {
            let evs = c.pump();
            let hit = evs.iter().any(&mut done);
            all.extend(evs);
            if hit {
                return all;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("sem o evento esperado; chegaram {all:?}");
    }

    #[test]
    fn user_agent_clause_names_rcheevos() {
        assert!(user_agent_clause().starts_with("rcheevos/"), "{}", user_agent_clause());
    }

    #[test]
    fn login_with_password_gets_the_token_and_forgets_the_password() {
        let (http, seen) = fake(vec![(
            "r=login2",
            r#"{"Success":true,"User":"Jogador","AvatarUrl":"","Token":"tok123","Score":42,"SoftcoreScore":3,"Messages":0}"#,
        )]);
        let c = Client::new(http).unwrap();
        c.login_password("jogador", "segredo");
        let evs = pump_until(&c, |e| matches!(e, Event::Login(_)));
        assert!(evs.contains(&Event::Login(Ok(()))), "{evs:?}");
        let u = c.user().unwrap();
        assert_eq!((u.display_name.as_str(), u.token.as_str(), u.score), ("Jogador", "tok123", 42));
        let reqs = seen.lock().unwrap();
        assert!(reqs[0].url.starts_with("https://retroachievements.org/dorequest.php"), "{}", reqs[0].url);
    }

    #[test]
    fn refused_login_reports_the_server_message() {
        let (http, _) = fake(vec![("r=login2", r#"{"Success":false,"Error":"Invalid user/password combination.","Code":"invalid_credentials"}"#)]);
        let c = Client::new(http).unwrap();
        c.login_password("x", "y");
        let evs = pump_until(&c, |e| matches!(e, Event::Login(_)));
        match &evs[0] {
            Event::Login(Err(m)) => assert!(m.contains("Invalid user/password"), "{m}"),
            e => panic!("{e:?}"),
        }
        assert!(c.user().is_none());
    }

    /// Carga completa contra respostas no formato do servidor: um set com
    /// uma conquista já ganha (hardcore) e uma que dispara quando o byte 0
    /// da RAM vira 1. O desbloqueio sai para o servidor como hardcore.
    #[test]
    fn loads_a_game_marks_earned_and_unlocks_from_ram() {
        let (http, seen) = fake(vec![
            ("r=login2", r#"{"Success":true,"User":"J","Token":"t","Score":0,"SoftcoreScore":0,"Messages":0}"#),
            (
                "r=achievementsets",
                r#"{"Success":true,"GameId":1,"Title":"Teste","ConsoleId":3,"ImageIconUrl":"https://media.retroachievements.org/Images/000001.png","RichPresenceGameId":1,"RichPresencePatch":"Display:\nNa fase @Number(0xH0001)","Sets":[{"AchievementSetId":1,"GameId":1,"Title":null,"Type":"core","ImageIconUrl":"https://media.retroachievements.org/Images/000001.png","Achievements":[{"ID":10,"Title":"Ja tenho","Description":"d","Flags":3,"Points":5,"MemAddr":"0xH0002=9","Author":"a","BadgeName":"00010","Created":1,"Modified":1,"Type":null,"Rarity":1,"RarityHardcore":1,"BadgeURL":"","BadgeLockedURL":""},{"ID":11,"Title":"Liga","Description":"byte 0 vira 1","Flags":3,"Points":10,"MemAddr":"0xH0000=1","Author":"a","BadgeName":"00011","Created":1,"Modified":1,"Type":null,"Rarity":1,"RarityHardcore":1,"BadgeURL":"","BadgeLockedURL":""}],"Leaderboards":[]}]}"#,
            ),
            ("r=startsession", r#"{"Success":true,"HardcoreUnlocks":[{"ID":10,"When":1}],"Unlocks":[],"ServerNow":2}"#),
            ("r=awardachievement", r#"{"Success":true,"Score":10,"SoftcoreScore":0,"AchievementID":11,"AchievementsRemaining":0}"#),
            ("r=ping", r#"{"Success":true}"#),
        ]);
        static mut RAM: [u8; 0x20000] = [0; 0x20000];
        // SAFETY: só este teste usa a RAM de mentira.
        let ram = unsafe { &mut *std::ptr::addr_of_mut!(RAM) };
        unsafe {
            memory_init(console::SNES, [(std::ptr::null_mut(), 0), (std::ptr::null_mut(), 0), (ram.as_mut_ptr(), ram.len()), (std::ptr::null_mut(), 0)])
        };
        ram[1] = 3;
        let c = Client::new(http).unwrap();
        c.set_hardcore(true);
        c.login_token("J", "t");
        c.load_game("0123456789abcdef0123456789abcdef");
        let evs = pump_until(&c, |e| matches!(e, Event::GameLoaded(_)));
        assert!(evs.contains(&Event::GameLoaded(Ok(()))), "{evs:?}");
        let g = c.game().unwrap();
        assert_eq!((g.title.as_str(), g.total, g.unlocked, g.points_unlocked), ("Teste", 2, 1, 5));
        let list = c.achievements();
        assert_eq!(list.iter().map(|a| (a.id, a.unlocked)).collect::<Vec<_>>().len(), 2);
        assert!(list.iter().any(|a| a.id == 10 && a.unlocked));
        assert!(c.hardcore());

        for _ in 0..3 {
            c.do_frame();
        }
        assert!(c.pump().iter().all(|e| !matches!(e, Event::Unlock { .. })));
        ram[0] = 1;
        c.do_frame();
        let evs = pump_until(&c, |e| matches!(e, Event::Unlock { .. }));
        assert!(evs.iter().any(|e| matches!(e, Event::Unlock { id: 11, points: 10, .. })), "{evs:?}");
        assert_eq!(c.rich_presence().as_deref(), Some("Na fase 3"));
        // O envio chega ao servidor como hardcore (h=1).
        let is_award = |r: &HttpRequest| r.post_data.as_deref().unwrap_or("").contains("r=awardachievement");
        for _ in 0..400 {
            if seen.lock().unwrap().iter().any(is_award) {
                break;
            }
            c.pump();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let award = seen.lock().unwrap().iter().find(|r| r.post_data.as_deref().unwrap_or("").contains("r=awardachievement")).cloned().unwrap();
        let post = award.post_data.unwrap();
        assert!(post.contains("a=11") && post.contains("h=1"), "{post}");
        drop(c);
        memory_destroy();
    }

    #[test]
    fn hardcore_settings_follow_the_rcheevos_list() {
        assert!(!setting_allowed("Snes9x", console::SNES, "snes9x_region", "pal"));
        assert!(setting_allowed("Snes9x", console::SNES, "snes9x_region", "auto"));
        assert!(setting_allowed("PCSX-ReARMed", console::PLAYSTATION, "pcsx_rearmed_dithering", "disabled"));
        assert!(setting_allowed("PCSX-ReARMed", console::PLAYSTATION, "pcsx_rearmed_show_bios_bootlogo", "enabled"));
    }
}
