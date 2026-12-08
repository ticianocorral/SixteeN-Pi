//! As telas do sistema: boot, escolha do console, lista de jogos e a mídia
//! entrando. Tudo em 1280×720, grafite com os botões do SNES americano, Varela Round.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use retroplay_domain::media::{Media, MediaArt, CARTRIDGE_BOX, DISC_BOX};
use retroplay_domain::osk::{Osk, OskKey};
use retroplay_domain::wifi::{psk_ok, Network};
use retroplay_domain::{media_art, AspectMode, Config, Console, InfoTable, Joypad, Library, Tab, Theme};

use crate::paint::{icons, pal, Align, Painter, H, W};
use sdl3::pixels::Color;

/// Segurar START+SELECT por tanto tempo na "Insira um cartucho" (modo
/// Zaparoo) abre as opções.
const ZAP_OPTIONS_HOLD_S: f32 = 3.0;
/// "Cartucho não reconhecido" fica na tela por tanto tempo.
const CARD_MSG_S: f32 = 3.0;


/// Quanto dura cada animação, em segundos.
/// O boot dura o bastante para ler uma curiosidade; A ou START pulam.
const BOOT_S: f32 = 5.5;
/// Quanto dura a mídia entrando antes de o jogo ligar.
pub const INSERT_S: f32 = 2.0;
/// Quanto o CD leva descendo até o prato (parado) na tela de inserção.
const DISC_DROP_S: f32 = 0.8;
/// O drive do PSX chega na rotação cheia (graus por segundo) em
/// `DISC_SPINUP_S`.
const DISC_RPM_DEG: f32 = 900.0;
const DISC_SPINUP_S: f32 = 0.6;

/// O ângulo do CD `t` segundos depois de encaixar: parado antes, acelera
/// de 0 até a rotação cheia e segue nela.
fn disc_spin(t: f32) -> f32 {
    if t <= 0.0 {
        0.0
    } else if t < DISC_SPINUP_S {
        0.5 * DISC_RPM_DEG / DISC_SPINUP_S * t * t
    } else {
        0.5 * DISC_RPM_DEG * DISC_SPINUP_S + DISC_RPM_DEG * (t - DISC_SPINUP_S)
    }
}
/// A linha da TV abrindo, no começo do boot.
const POWER_ON_S: f32 = 0.35;

/// Quantas linhas das opções cabem de uma vez (o resto rola).
const OPT_ROWS: usize = 11;

/// Repetição ao segurar cima/baixo na lista.
const REPEAT_DELAY_S: f32 = 0.35;
const REPEAT_EVERY_S: f32 = 0.06;

/// Lista de jogos: altura da linha, topo e quantas cabem.
const ROW_H: f32 = 28.0;
const LIST_TOP: f32 = 84.0;
/// Altura da faixa do cabeçalho da lista de jogos.
const HEADER_H: f32 = 72.0;
const LIST_ROWS: usize = 21;
/// A lista ocupa 47% da tela.
const LIST_W: f32 = W * 0.47;

/// O quadro da capa (1:1 em 720p).
const COVER: (f32, f32) = (560.0, 420.0);

#[derive(Debug, Clone, PartialEq)]
pub enum Screen {
    Boot,
    Consoles,
    Games,
    /// A mídia entrando; ao terminar, o jogo liga.
    Insert { console: Console, game: PathBuf, title: String },
    /// Configurações (SELECT no console ou na lista). `back` é para onde B volta.
    Options { back: Box<Screen> },
    /// Redes Wi-Fi (Opções → Wi-Fi).
    Wifi { back: Box<Screen> },
    /// Teclado na tela para uma senha.
    Keyboard { kb: Kb, back: Box<Screen> },
    /// Opções → Sobre.
    About { back: Box<Screen> },
    /// Opções → RetroAchievements: entrar com usuário e senha.
    RetroAchievements { back: Box<Screen> },
    /// Opções → Informações técnicas.
    TechInfo { back: Box<Screen> },
    /// "Insira um cartucho": a tela do Zaparoo. No modo Zaparoo é a tela
    /// inicial (`back` = None); fora dele aparece quando um cartão encosta,
    /// e B volta para `back`.
    InsertCard { back: Option<Box<Screen>> },
    /// O manual do jogo, uma imagem por página (`assets/<console>/manual/`).
    Manual { title: String, pages: Vec<PathBuf>, page: usize },
    /// Orientação do primeiro boot: só vira imagem (`shot firstboot`), que o
    /// Pi mostra no framebuffer enquanto o Pi OS prepara o cartão.
    FirstBoot,
}

/// Para que é o teclado.
#[derive(Debug, Clone, PartialEq)]
pub enum Kb {
    /// Senha da rede com este nome.
    WifiPsk(String),
    /// Nova senha do usuário retroplay (SSH).
    SshPassword,
    /// Usuário e senha do RetroAchievements.
    RaUser,
    RaPass,
}

/// A atualização pela rede, como a linha "Atualização" mostra.
#[derive(Debug, Clone, Default)]
pub enum UpdState {
    /// Sem `update_url` no retroplay.cfg (ou rede desligada).
    #[default]
    Off,
    Checking,
    UpToDate,
    Available(retroplay_domain::update::Manifest),
    Installing(String),
    /// Instalada: o sistema reinicia.
    Installed(String),
    Failed(String),
}

/// O que a tela de Wi-Fi sabe, atualizado pelo sistema quando o
/// `retroplay-net` responde.
#[derive(Debug, Clone, Default)]
pub struct WifiView {
    pub networks: Vec<Network>,
    pub scanning: bool,
    /// Rede em que está conectando agora.
    pub connecting: Option<String>,
    /// Resultado da última tentativa.
    pub status: Option<String>,
}

impl WifiView {
    pub fn current(&self) -> Option<&str> {
        self.networks.iter().find(|n| n.active).map(|n| n.ssid.as_str())
    }
}

/// As linhas da tela de opções, na ordem.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opt {
    Network,
    Wifi,
    Ssh,
    SshPassword,
    Aspect,
    Theme,
    Curve,
    Stats,
    Zaparoo,
    RetroAchievements,
    Rescan,
    Update,
    About,
    TechInfo,
    PowerOff,
}

impl Opt {
    pub const ALL: [Opt; 15] = [
        Opt::Network,
        Opt::Wifi,
        Opt::Ssh,
        Opt::SshPassword,
        Opt::Aspect,
        Opt::Theme,
        Opt::Curve,
        Opt::Stats,
        Opt::Zaparoo,
        Opt::RetroAchievements,
        Opt::Rescan,
        Opt::Update,
        Opt::About,
        Opt::TechInfo,
        Opt::PowerOff,
    ];
}

/// O que a tela pede ao sistema.
pub enum Action {
    Launch { console: Console, game: PathBuf },
    /// A config mudou: gravar `retroplay.cfg` e aplicar.
    Config(Config),
    /// Rede mudou: ligar/desligar Wi-Fi, pasta de jogos e SSH.
    Network(bool),
    /// Ler a pasta de jogos de novo.
    Rescan,
    /// Desligar o console (o Pi).
    PowerOff,
    /// Procurar redes Wi-Fi (`fresh`: de novo, não a última lista).
    WifiScan { fresh: bool },
    /// Conectar numa rede (sem senha se for aberta).
    WifiConnect { ssid: String, psk: Option<String> },
    /// Ligar/desligar o SSH (a config já mudou).
    Ssh(bool),
    /// Trocar a senha do usuário retroplay.
    SshPassword(String),
    /// Procurar atualização / instalar a encontrada.
    UpdateCheck,
    UpdateInstall(retroplay_domain::update::Manifest),
    /// Entrar no RetroAchievements (a senha não é gravada).
    RaLogin { user: String, password: String },
    /// Sair da conta do RetroAchievements.
    RaLogout,
}

/// A tela do RetroAchievements: o que foi digitado e a conta conectada.
#[derive(Debug, Clone, Default)]
pub struct RaView {
    /// (usuário, pontos) da conta conectada.
    pub account: Option<(String, i64)>,
    pub user: String,
    /// A senha digitada, até o login: nunca gravada.
    pass: String,
    pub busy: bool,
    pub status: Option<String>,
    sel: usize,
}

pub struct Menu {
    pub lib: Library,
    media_root: PathBuf,
    /// Manual de cada jogo, procurado uma vez só (a lista não varre o disco a cada quadro).
    manuals: std::cell::RefCell<HashMap<PathBuf, Option<Vec<PathBuf>>>>,
    infos: HashMap<Console, InfoTable>,
    pub screen: Screen,
    /// Qual curiosidade (de `FACTS`) este boot mostra.
    boot_fact: usize,
    /// Instante (s) em que a tela atual começou.
    since: f32,
    console: usize,
    /// Seleção e rolagem da lista, por console.
    sel: HashMap<Tab, (usize, usize)>,
    held_since: Option<f32>,
    last_repeat: f32,
    pub cfg: Config,
    opt: usize,
    /// "Desligar" pede um segundo A para confirmar.
    confirm_off: bool,
    /// Endereço na rede, para mostrar nas opções.
    pub address: Option<String>,
    /// A hora ("21:30"), na tela de consoles. O sistema atualiza a cada
    /// quadro.
    pub clock: String,
    pub wifi: WifiView,
    pub ra: RaView,
    wifi_sel: usize,
    osk: Osk,
    osk_err: Option<&'static str>,
    /// Recado na linha de baixo das opções ("senha do SSH trocada").
    pub note: Option<String>,
    /// Cartão encostado, esperando o launcher do Zaparoo (desde quando).
    card_reading: Option<f32>,
    /// Recado na "Insira um cartucho" e desde quando.
    card_msg: Option<(String, f32)>,
    /// START+SELECT seguros desde quando (modo Zaparoo).
    hold_since: Option<f32>,
    /// A API do Zaparoo Core está conectada.
    pub zaparoo_online: bool,
    /// As linhas de "Informações técnicas" (o sistema atualiza).
    pub tech: Vec<(String, String)>,
    pub update: UpdState,
}

fn tag_color(c: Console) -> (Color, Color) {
    match c {
        Console::Nes => (Color::RGB(0x9b, 0x9b, 0x9b), Color::RGB(0x5a, 0x5a, 0x5a)),
        Console::Snes => (pal::SOFT(), pal::SEL()),
        Console::Psx => (Color::RGB(0x4a, 0x4a, 0x52), Color::RGB(0x18, 0x18, 0x1c)),
        Console::Genesis => (Color::RGB(0x2c, 0x2c, 0x2c), Color::RGB(0, 0, 0)),
        Console::Gb => (Color::RGB(0xa8, 0xa8, 0x9c), Color::RGB(0x5c, 0x5c, 0x54)),
    }
}

/// A cor do bloco da aba (sem foto do console): os Extras, em cinza neutro.
fn tab_color(t: Tab) -> (Color, Color) {
    match t {
        Tab::Console(c) => tag_color(c),
        Tab::Extras => (Color::RGB(0x7a, 0x79, 0x84), Color::RGB(0x34, 0x33, 0x3b)),
    }
}

fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Contorno tracejado (o cartucho-fantasma).
/// Anel de raio `r` e espessura `t` (segmentos de reta).
fn ring(p: &mut Painter, cx: f32, cy: f32, r: f32, t: f32, c: Color) {
    let n = 48;
    for i in 0..n {
        let (a0, a1) = (i as f32 / n as f32 * std::f32::consts::TAU, (i + 1) as f32 / n as f32 * std::f32::consts::TAU);
        p.line(cx + r * a0.cos(), cy + r * a0.sin(), cx + r * a1.cos(), cy + r * a1.sin(), t, c);
    }
}

/// Um pedaço de uma linha de infos: texto, ou um ícone de fonte de dados.
enum Seg {
    T(String),
    I((&'static str, &'static [u8])),
}

/// A linha "região · [IGDB] nota · [HLTB] zerar", centrada em `mid`.
/// A largura de uma linha de `info_row`.
fn info_width(p: &mut Painter, segs: &[Seg], px: f32) -> f32 {
    let icon = (px * 1.15).round();
    segs.iter()
        .map(|s| match s {
            Seg::T(t) => p.assets.measure(t, px),
            Seg::I(_) => icon + 5.0,
        })
        .sum()
}

fn info_row(p: &mut Painter, segs: &[Seg], px: f32, mid: f32, y: f32, c: Color) {
    let icon = (px * 1.15).round();
    let total = info_width(p, segs, px);
    let mut x = mid - total / 2.0;
    for s in segs {
        match s {
            Seg::T(t) => {
                x += p.text(t, px, x, y, c, Align::Left);
            }
            Seg::I(i) => {
                p.icon(*i, x, y + (px * 1.25 - icon) / 2.0, icon);
                x += icon + 5.0;
            }
        }
    }
}

/// Os pedaços de "região · nota · zerar" de um jogo.
fn info_segs(info: &retroplay_domain::info::GameInfo) -> Vec<Seg> {
    let mut segs: Vec<Seg> = Vec::new();
    let sep = |segs: &mut Vec<Seg>| {
        if !segs.is_empty() {
            segs.push(Seg::T("  ·  ".into()));
        }
    };
    if let Some(r) = &info.region {
        segs.push(Seg::T(r.clone()));
    }
    if let Some(n) = info.rating {
        sep(&mut segs);
        segs.push(Seg::I(icons::IGDB));
        segs.push(Seg::T(n.to_string()));
    }
    if let Some(m) = info.main_min {
        sep(&mut segs);
        segs.push(Seg::I(icons::HLTB));
        segs.push(Seg::T(retroplay_domain::info::human_minutes(m)));
    }
    segs
}

/// Nome longo cortado com reticências.
fn short(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let mut t: String = s.chars().take(max - 1).collect();
    t.push('…');
    t
}

fn label(c: Console) -> &'static str {
    match c {
        Console::Nes => "NES",
        Console::Snes => "Super Nintendo",
        Console::Psx => "PlayStation",
        Console::Genesis => "Mega Drive",
        Console::Gb => "Game Boy",
    }
}

fn tab_label(t: Tab) -> &'static str {
    match t {
        Tab::Console(c) => label(c),
        Tab::Extras => "Extras",
    }
}

impl Menu {
    pub fn new(lib: Library, media_root: &Path, now: f32) -> Self {
        let infos = Console::ALL
            .into_iter()
            .filter(|c| !lib.games_of(*c).is_empty())
            .map(|c| (c, InfoTable::load(&media_root.join(c.dir_name()).join("infos"))))
            .collect();
        let boot_fact = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.subsec_nanos() as usize);
        Menu {
            lib,
            media_root: media_root.to_path_buf(),
            manuals: Default::default(),
            infos,
            screen: Screen::Boot,
            boot_fact: boot_fact % crate::facts::boot_len(),
            since: now,
            console: 0,
            sel: HashMap::new(),
            held_since: None,
            last_repeat: 0.0,
            cfg: Config::default(),
            opt: 0,
            confirm_off: false,
            address: None,
            clock: String::new(),
            wifi: WifiView::default(),
            ra: RaView::default(),
            wifi_sel: 0,
            osk: Osk::default(),
            osk_err: None,
            note: None,
            card_reading: None,
            card_msg: None,
            hold_since: None,
            zaparoo_online: false,
            tech: Vec::new(),
            update: UpdState::Off,
        }
    }

    pub fn select_console(&mut self, c: Console) {
        if let Some(i) = self.lib.consoles.iter().position(|(x, _)| *x == Tab::of(c)) {
            self.console = i;
        }
    }

    /// Troca a biblioteca (reindexar) sem perder o console atual.
    pub fn set_library(&mut self, lib: Library) {
        let cur = self.lib.consoles.get(self.console).map(|(t, _)| *t);
        self.lib = lib;
        self.console = cur.and_then(|c| self.lib.consoles.iter().position(|(x, _)| *x == c)).unwrap_or(0);
        self.sel.clear();
    }

    /// O estado da atualização em texto (Informações técnicas).
    pub fn update_text(&self) -> String {
        match &self.update {
            UpdState::Off if self.cfg.update_url.is_none() => "sem endereço (update_url)".into(),
            UpdState::Off => "rede desligada".into(),
            UpdState::Checking => "procurando…".into(),
            UpdState::UpToDate => "em dia".into(),
            UpdState::Available(m) => format!("v{} disponível", m.version),
            UpdState::Installing(v) => format!("instalando v{v}"),
            UpdState::Installed(v) => format!("v{v} instalada, reiniciando"),
            UpdState::Failed(e) => format!("falhou: {e}"),
        }
    }

    /// A tela de descanso: "Insira um cartucho" no modo Zaparoo; senão a
    /// lista (ou a escolha do console).
    pub fn home(&self) -> Screen {
        if self.cfg.zaparoo_mode {
            Screen::InsertCard { back: None }
        } else if self.lib.consoles.len() == 1 {
            Screen::Games
        } else {
            Screen::Consoles
        }
    }

    /// Cartão encostou: "Lendo o cartão…" até o launcher chegar.
    pub fn card_reading(&mut self, now: f32) {
        if !matches!(self.screen, Screen::InsertCard { .. }) {
            let back = if self.cfg.zaparoo_mode { None } else { Some(Box::new(self.resting_screen())) };
            self.go(Screen::InsertCard { back }, now);
        }
        self.card_reading = Some(now);
        self.card_msg = None;
    }

    /// O launcher chegou: a mídia entra e o jogo liga.
    pub fn card_boot(&mut self, console: Console, game: PathBuf, now: f32) {
        self.card_reading = None;
        self.card_msg = None;
        let title = self
            .lib
            .games_of(console)
            .into_iter()
            .find(|g| g.path == game)
            .map(|g| g.title.clone())
            .unwrap_or_else(|| retroplay_domain::library::display_title(&game));
        self.select_console(console);
        self.go(Screen::Insert { console, game, title }, now);
    }

    /// Nenhum launcher em 3 s.
    pub fn card_unknown(&mut self, now: f32) {
        self.card_reading = None;
        self.card_msg = Some(("Cartucho não reconhecido.".into(), now));
        if !matches!(self.screen, Screen::InsertCard { .. }) {
            let back = if self.cfg.zaparoo_mode { None } else { Some(Box::new(self.resting_screen())) };
            self.go(Screen::InsertCard { back }, now);
        }
    }

    /// Para onde voltar sem perder o lugar: a tela atual, se for de lista.
    fn resting_screen(&self) -> Screen {
        match &self.screen {
            Screen::Consoles | Screen::Games => self.screen.clone(),
            _ => self.home(),
        }
    }

    fn open_options(&mut self, now: f32) -> Option<Action> {
        let back = Box::new(self.screen.clone());
        self.opt = 0;
        self.confirm_off = false;
        self.note = None;
        self.go(Screen::Options { back }, now);
        // A linha do Wi-Fi mostra a rede atual.
        self.scan(false)
    }

    fn scan(&mut self, fresh: bool) -> Option<Action> {
        if !self.cfg.network || self.wifi.scanning {
            return None;
        }
        self.wifi.scanning = true;
        Some(Action::WifiScan { fresh })
    }

    /// O `retroplay-net scan` respondeu.
    pub fn wifi_scanned(&mut self, nets: Vec<Network>) {
        self.wifi.networks = nets;
        self.wifi.scanning = false;
        self.wifi_sel = self.wifi_sel.min(self.wifi.networks.len().saturating_sub(1));
    }

    /// O `retroplay-net connect` respondeu.
    pub fn wifi_connected(&mut self, r: Result<String, String>) {
        let ssid = self.wifi.connecting.take().unwrap_or_default();
        self.wifi.status = Some(match r {
            Ok(s) => format!("Conectado em {s}."),
            Err(e) => {
                log::warn!("wi-fi {ssid}: {e}");
                format!("Não conectou em {ssid}. Senha errada ou rede longe?")
            }
        });
    }

    /// O login do RetroAchievements terminou.
    pub fn ra_logged(&mut self, r: Result<crate::ra::Account, String>) {
        self.ra.busy = false;
        self.ra.pass.clear();
        match r {
            Ok(a) => {
                self.ra.user = a.user.clone();
                self.ra.account = Some((a.user, a.points));
                self.ra.status = Some("Conectado.".into());
            }
            Err(e) => {
                log::warn!("retroachievements: login: {e}");
                self.ra.status = Some(format!("Não entrou: {}", short(&e, 50)));
            }
        }
    }

    fn draw_ra(&self, p: &mut Painter) {
        p.text("RetroAchievements", 30.0, 56.0, 40.0, pal::LIGHT(), Align::Left);
        p.text("modo hardcore", 18.0, W - 56.0, 48.0, pal::LILAC(), Align::Right);
        let pass = if self.ra.pass.is_empty() { String::new() } else { "•".repeat(self.ra.pass.chars().count().min(16)) };
        let rows = [("Usuário", self.ra.user.clone()), ("Senha", pass)];
        for (i, (k, v)) in rows.iter().enumerate() {
            let y = 140.0 + i as f32 * 64.0;
            if self.ra.sel == i {
                p.fill(260.0, y - 8.0, 760.0, 48.0, pal::SEL());
                p.fill(260.0, y - 8.0, 4.0, 48.0, pal::PURPLE());
            }
            p.text(k, 24.0, 284.0, y, pal::LIGHT(), Align::Left);
            p.frame(560.0, y - 4.0, 440.0, 40.0, 2.0, pal::DARK(), pal::SLOT());
            p.text(&short(v, 28), 22.0, 576.0, y + 1.0, pal::WHITE(), Align::Left);
        }
        let (bw, bh, by) = (240.0, 50.0, 290.0);
        let bx = W / 2.0 - bw / 2.0;
        let fill = if self.ra.sel == 2 { pal::PURPLE() } else { pal::SEL() };
        p.fill(bx + bh / 2.0, by, bw - bh, bh, fill);
        p.circle(bx + bh / 2.0, by + bh / 2.0, bh / 2.0, fill);
        p.circle(bx + bw - bh / 2.0, by + bh / 2.0, bh / 2.0, fill);
        let label = if self.ra.busy { "Entrando…" } else { "Entrar" };
        p.text(label, 20.0, W / 2.0, by + 12.0, pal::WHITE(), Align::Center);
        // A conta conectada (bolinha verde) ou o último recado.
        let line = match (&self.ra.status, &self.ra.account) {
            (Some(s), _) if !s.starts_with("Conectado") => Some((s.clone(), None)),
            (_, Some((u, pts))) => Some((format!("Conectado como {u} · {pts} pontos"), Some(Color::RGB(0x6F, 0xD3, 0x8A)))),
            (Some(s), None) => Some((s.clone(), None)),
            _ => None,
        };
        if let Some((st, dot)) = line {
            let sw = p.assets.measure(&st, 20.0);
            if let Some(c) = dot {
                p.circle(W / 2.0 - sw / 2.0 - 4.0, 386.0, 6.0, c);
            }
            p.text(&st, 20.0, W / 2.0 + if dot.is_some() { 10.0 } else { 0.0 }, 374.0, pal::GREY(), Align::Center);
        }
        let notes = [
            "Hardcore sempre: sem save state e sem cheats.",
            "A senha é usada uma vez para pegar o token; ela não fica gravada.",
            "Precisa da rede. Sem rede, as conquistas ficam guardadas e vão depois.",
        ];
        for (i, n) in notes.iter().enumerate() {
            p.text(n, 18.0, W / 2.0, 450.0 + i as f32 * 30.0, pal::DARK(), Align::Center);
        }
        let mut hints = vec![("A", "editar / entrar", pal::PURPLE())];
        if self.ra.account.is_some() {
            hints.push(("X", "sair da conta", pal::LILAC()));
        }
        hints.push(("B", "voltar", pal::PURPLE()));
        Self::hint(p, &hints, W / 2.0 - 260.0, 652.0);
    }

    fn open_keyboard(&mut self, kb: Kb, now: f32) {
        self.osk = Osk::default();
        self.osk_err = None;
        if kb == Kb::RaUser {
            // O usuário aparece (não é senha) e começa com o já digitado.
            self.osk.text = self.ra.user.clone();
            self.osk.show = true;
        }
        let back = Box::new(self.screen.clone());
        self.go(Screen::Keyboard { kb, back }, now);
    }

    /// START (ou "ok") no teclado: confere e manda.
    fn submit(&mut self, kb: Kb, back: Screen, now: f32) -> Option<Action> {
        let text = self.osk.text.clone();
        match kb {
            Kb::WifiPsk(ssid) => {
                if !psk_ok(&text) {
                    self.osk_err = Some("A senha do Wi-Fi tem de 8 a 63 caracteres.");
                    return None;
                }
                self.osk = Osk::default();
                self.wifi.connecting = Some(ssid.clone());
                self.wifi.status = None;
                self.go(back, now);
                Some(Action::WifiConnect { ssid, psk: Some(text) })
            }
            Kb::RaUser => {
                self.ra.user = text.trim().to_string();
                self.ra.sel = 1;
                self.osk = Osk::default();
                self.go(back, now);
                None
            }
            Kb::RaPass => {
                self.ra.pass = text;
                self.ra.sel = 2;
                self.osk = Osk::default();
                self.go(back, now);
                None
            }
            Kb::SshPassword => {
                if text.chars().count() < 6 {
                    self.osk_err = Some("A senha precisa de pelo menos 6 caracteres.");
                    return None;
                }
                self.osk = Osk::default();
                self.note = Some("Trocando a senha do SSH…".into());
                self.go(back, now);
                Some(Action::SshPassword(text))
            }
        }
    }

    /// O boot começa já depois da linha da TV abrindo (o splash do Pi
    /// mostrou o logo antes do app abrir).
    pub fn skip_power_on(&mut self) {
        self.since -= POWER_ON_S;
    }

    /// O boot está nos últimos instantes (a biblioteca precisa estar pronta).
    pub fn boot_finishing(&self, now: f32) -> bool {
        matches!(self.screen, Screen::Boot) && now - self.since >= BOOT_S - 0.1
    }

    pub fn go(&mut self, s: Screen, now: f32) {
        self.screen = s;
        self.since = now;
    }

    fn current(&self) -> Option<(Tab, &[retroplay_domain::Game])> {
        self.lib.consoles.get(self.console).map(|(c, g)| (*c, g.as_slice()))
    }

    /// As páginas do manual de `game`, se ele tiver (com cache).
    fn manual_of(&self, console: Console, game: &Path) -> Option<Vec<PathBuf>> {
        self.manuals
            .borrow_mut()
            .entry(game.to_path_buf())
            .or_insert_with(|| retroplay_domain::manual::find_manual(&self.media_root, console, game))
            .clone()
    }

    /// Atualiza com os botões apertados agora (`pressed`) e segurados.
    pub fn update(&mut self, pressed: Joypad, held: Joypad, now: f32) -> Option<Action> {
        let t = now - self.since;
        match self.screen.clone() {
            Screen::Boot => {
                let skip = t > POWER_ON_S + 1.0 && (pressed.held(Joypad::A) || pressed.held(Joypad::START));
                if t >= BOOT_S || skip {
                    let next = self.home();
                    self.go(next, now);
                }
            }
            Screen::InsertCard { back } => {
                if self.card_msg.as_ref().is_some_and(|(_, at)| now - at > CARD_MSG_S) {
                    self.card_msg = None;
                }
                match back {
                    // Fora do modo Zaparoo: B volta para onde estava.
                    Some(back) => {
                        if pressed.held(Joypad::B) {
                            self.card_reading = None;
                            self.go(*back, now);
                        } else if pressed.held(Joypad::SELECT) {
                            return self.open_options(now);
                        }
                    }
                    // Modo Zaparoo: só segurando START+SELECT por 3 s.
                    None => {
                        if held.held(Joypad::START | Joypad::SELECT) {
                            let since = *self.hold_since.get_or_insert(now);
                            if now - since >= ZAP_OPTIONS_HOLD_S {
                                self.hold_since = None;
                                return self.open_options(now);
                            }
                        } else {
                            self.hold_since = None;
                        }
                    }
                }
            }
            Screen::Consoles => {
                if pressed.held(Joypad::SELECT) {
                    return self.open_options(now);
                }
                let n = self.lib.consoles.len();
                if n > 0 {
                    if pressed.held(Joypad::LEFT) {
                        self.console = (self.console + n - 1) % n;
                    }
                    if pressed.held(Joypad::RIGHT) {
                        self.console = (self.console + 1) % n;
                    }
                    if pressed.held(Joypad::A) {
                        self.go(Screen::Games, now);
                    }
                }
            }
            Screen::Games => {
                if pressed.held(Joypad::SELECT) {
                    return self.open_options(now);
                }
                // Campos separados: a lista fica emprestada enquanto o resto muda.
                let (tab, games) = self.lib.consoles.get(self.console).map(|(t, g)| (*t, g.as_slice()))?;
                let len = games.len();
                let (mut sel, mut top) = self.sel.get(&tab).copied().unwrap_or((0, 0));
                let mut step = |d: isize| {
                    sel = (sel as isize + d).clamp(0, len as isize - 1) as usize;
                };
                // Cima/baixo com repetição ao segurar.
                let dir = if held.held(Joypad::UP) {
                    -1
                } else if held.held(Joypad::DOWN) {
                    1
                } else {
                    0
                };
                if pressed.held(Joypad::UP) || pressed.held(Joypad::DOWN) {
                    step(dir);
                    self.held_since = Some(now);
                    self.last_repeat = now;
                } else if dir != 0 {
                    if let Some(h) = self.held_since {
                        if now - h > REPEAT_DELAY_S && now - self.last_repeat > REPEAT_EVERY_S {
                            step(dir);
                            self.last_repeat = now;
                        }
                    }
                } else {
                    self.held_since = None;
                }
                if pressed.held(Joypad::LEFT) {
                    step(-(LIST_ROWS as isize));
                }
                if pressed.held(Joypad::RIGHT) {
                    step(LIST_ROWS as isize);
                }
                // L/R: pula para a letra anterior/próxima.
                if pressed.held(Joypad::L) || pressed.held(Joypad::R) {
                    let first = |i: usize| games[i].title.chars().next().map(|c| c.to_ascii_lowercase());
                    let cur = first(sel);
                    if pressed.held(Joypad::R) {
                        if let Some(i) = (sel..len).find(|&i| first(i) != cur) {
                            sel = i;
                        }
                    } else if sel > 0 {
                        let prev = first(sel - 1);
                        let mut i = sel - 1;
                        while i > 0 && first(i - 1) == prev {
                            i -= 1;
                        }
                        sel = i;
                    }
                }
                if sel < top {
                    top = sel;
                }
                if sel >= top + LIST_ROWS {
                    top = sel + 1 - LIST_ROWS;
                }
                self.sel.insert(tab, (sel, top));

                if pressed.held(Joypad::Y) {
                    if let Some(g) = games.get(sel) {
                        if let Some(pages) = self.manual_of(g.console, &g.path) {
                            let s = Screen::Manual { title: g.title.clone(), pages, page: 0 };
                            self.go(s, now);
                            return None;
                        }
                    }
                }
                if pressed.held(Joypad::A) {
                    if let Some(g) = games.get(sel) {
                        let s = Screen::Insert { console: g.console, game: g.path.clone(), title: g.title.clone() };
                        self.go(s, now);
                    }
                } else if pressed.held(Joypad::B) {
                    self.go(Screen::Consoles, now);
                }
            }
            Screen::Options { back } => {
                let n = Opt::ALL.len();
                if pressed.held(Joypad::UP) {
                    self.opt = (self.opt + n - 1) % n;
                    self.confirm_off = false;
                    self.note = None;
                }
                if pressed.held(Joypad::DOWN) {
                    self.opt = (self.opt + 1) % n;
                    self.confirm_off = false;
                    self.note = None;
                }
                if pressed.held(Joypad::B) || pressed.held(Joypad::SELECT) {
                    // O modo Zaparoo pode ter mudado aqui: a volta segue o modo.
                    let dest = match (*back, self.cfg.zaparoo_mode) {
                        (_, true) => Screen::InsertCard { back: None },
                        (Screen::InsertCard { back: None }, false) => self.home(),
                        (b, false) => b,
                    };
                    self.go(dest, now);
                    return None;
                }
                let change = pressed.held(Joypad::A) || pressed.held(Joypad::LEFT) || pressed.held(Joypad::RIGHT);
                if !change {
                    return None;
                }
                match Opt::ALL[self.opt] {
                    Opt::Network => {
                        self.cfg.network = !self.cfg.network;
                        return Some(Action::Network(self.cfg.network));
                    }
                    Opt::Wifi if pressed.held(Joypad::A) => {
                        self.wifi_sel = 0;
                        self.wifi.status = None;
                        let back = Box::new(self.screen.clone());
                        self.go(Screen::Wifi { back }, now);
                        return self.scan(true);
                    }
                    Opt::Ssh => {
                        self.cfg.ssh = !self.cfg.ssh;
                        return Some(Action::Ssh(self.cfg.ssh));
                    }
                    Opt::SshPassword if pressed.held(Joypad::A) => {
                        self.open_keyboard(Kb::SshPassword, now);
                    }
                    Opt::Aspect => {
                        self.cfg.aspect = self.cfg.aspect.toggled();
                        return Some(Action::Config(self.cfg.clone()));
                    }
                    Opt::Theme => {
                        self.cfg.theme = self.cfg.theme.next();
                        return Some(Action::Config(self.cfg.clone()));
                    }
                    Opt::Curve => {
                        self.cfg.curve = !self.cfg.curve;
                        return Some(Action::Config(self.cfg.clone()));
                    }
                    Opt::Stats => {
                        self.cfg.show_stats = !self.cfg.show_stats;
                        return Some(Action::Config(self.cfg.clone()));
                    }
                    Opt::Zaparoo => {
                        self.cfg.zaparoo_mode = !self.cfg.zaparoo_mode;
                        return Some(Action::Config(self.cfg.clone()));
                    }
                    Opt::RetroAchievements if pressed.held(Joypad::A) => {
                        self.ra.sel = if self.ra.account.is_some() { 2 } else { 0 };
                        self.ra.status = None;
                        let back = Box::new(self.screen.clone());
                        self.go(Screen::RetroAchievements { back }, now);
                    }
                    Opt::Rescan if pressed.held(Joypad::A) => return Some(Action::Rescan),
                    Opt::Update if pressed.held(Joypad::A) => match self.update.clone() {
                        UpdState::Available(m) => {
                            self.update = UpdState::Installing(m.version.to_string());
                            return Some(Action::UpdateInstall(m));
                        }
                        UpdState::Checking | UpdState::Installing(_) | UpdState::Installed(_) => {}
                        _ if self.cfg.update_url.is_some() && self.cfg.network => {
                            self.update = UpdState::Checking;
                            return Some(Action::UpdateCheck);
                        }
                        _ => {}
                    },
                    Opt::About if pressed.held(Joypad::A) => {
                        let back = Box::new(self.screen.clone());
                        self.go(Screen::About { back }, now);
                    }
                    Opt::TechInfo if pressed.held(Joypad::A) => {
                        let back = Box::new(self.screen.clone());
                        self.go(Screen::TechInfo { back }, now);
                    }
                    Opt::PowerOff if pressed.held(Joypad::A) => {
                        if self.confirm_off {
                            return Some(Action::PowerOff);
                        }
                        self.confirm_off = true;
                    }
                    _ => {}
                }
            }
            Screen::Wifi { back } => {
                if pressed.held(Joypad::B) || pressed.held(Joypad::SELECT) {
                    self.go(*back, now);
                    return None;
                }
                let n = self.wifi.networks.len();
                if n > 0 && pressed.held(Joypad::UP) {
                    self.wifi_sel = (self.wifi_sel + n - 1) % n;
                }
                if n > 0 && pressed.held(Joypad::DOWN) {
                    self.wifi_sel = (self.wifi_sel + 1) % n;
                }
                if pressed.held(Joypad::X) {
                    return self.scan(true);
                }
                if pressed.held(Joypad::A) && self.wifi.connecting.is_none() {
                    let net = self.wifi.networks.get(self.wifi_sel)?.clone();
                    if net.active {
                        return None;
                    }
                    if net.secure {
                        self.open_keyboard(Kb::WifiPsk(net.ssid), now);
                    } else {
                        self.wifi.connecting = Some(net.ssid.clone());
                        self.wifi.status = None;
                        return Some(Action::WifiConnect { ssid: net.ssid, psk: None });
                    }
                }
            }
            Screen::Keyboard { kb, back } => {
                let any = pressed.0 != 0;
                if any {
                    self.osk_err = None;
                }
                if pressed.held(Joypad::UP) {
                    self.osk.step(0, -1);
                }
                if pressed.held(Joypad::DOWN) {
                    self.osk.step(0, 1);
                }
                if pressed.held(Joypad::LEFT) {
                    self.osk.step(-1, 0);
                }
                if pressed.held(Joypad::RIGHT) {
                    self.osk.step(1, 0);
                }
                if pressed.held(Joypad::X) {
                    self.osk.next_layer();
                }
                if pressed.held(Joypad::Y) {
                    self.osk.type_char(' ');
                }
                if pressed.held(Joypad::B) {
                    if self.osk.text.is_empty() {
                        self.go(*back, now);
                        return None;
                    }
                    self.osk.delete();
                }
                let done = (pressed.held(Joypad::A) && self.osk.press()) || pressed.held(Joypad::START);
                if done {
                    return self.submit(kb, *back, now);
                }
            }
            Screen::RetroAchievements { back } => {
                if pressed.held(Joypad::B) {
                    self.go(*back, now);
                    return None;
                }
                if pressed.held(Joypad::UP) {
                    self.ra.sel = (self.ra.sel + 2) % 3;
                }
                if pressed.held(Joypad::DOWN) {
                    self.ra.sel = (self.ra.sel + 1) % 3;
                }
                if pressed.held(Joypad::X) && self.ra.account.is_some() && !self.ra.busy {
                    self.ra.account = None;
                    self.ra.status = Some("Você saiu da conta.".into());
                    return Some(Action::RaLogout);
                }
                if pressed.held(Joypad::A) && !self.ra.busy {
                    match self.ra.sel {
                        0 => self.open_keyboard(Kb::RaUser, now),
                        1 => self.open_keyboard(Kb::RaPass, now),
                        _ => {
                            if self.ra.user.trim().is_empty() || self.ra.pass.is_empty() {
                                self.ra.status = Some("Preencha usuário e senha.".into());
                                return None;
                            }
                            self.ra.busy = true;
                            self.ra.status = Some("Entrando…".into());
                            let password = std::mem::take(&mut self.ra.pass);
                            return Some(Action::RaLogin { user: self.ra.user.trim().to_string(), password });
                        }
                    }
                }
            }
            Screen::FirstBoot => {}
            Screen::Manual { title, pages, page } => {
                let last = pages.len().saturating_sub(1);
                let target = if pressed.held(Joypad::RIGHT) || pressed.held(Joypad::R) || pressed.held(Joypad::DOWN) {
                    (page + 1).min(last)
                } else if pressed.held(Joypad::LEFT) || pressed.held(Joypad::L) || pressed.held(Joypad::UP) {
                    page.saturating_sub(1)
                } else {
                    page
                };
                if pressed.held(Joypad::B) || pressed.held(Joypad::SELECT) || pressed.held(Joypad::Y) {
                    self.go(Screen::Games, now);
                } else if target != page {
                    self.screen = Screen::Manual { title, pages, page: target };
                }
            }
            Screen::About { back } | Screen::TechInfo { back } => {
                if pressed.held(Joypad::B) || pressed.held(Joypad::SELECT) || pressed.held(Joypad::A) {
                    self.go(*back, now);
                }
            }
            Screen::Insert { console, game, .. } => {
                if t >= INSERT_S {
                    // Ao voltar do jogo: a lista, ou "insira" no modo Zaparoo.
                    let next = if self.cfg.zaparoo_mode { Screen::InsertCard { back: None } } else { Screen::Games };
                    self.go(next, now);
                    return Some(Action::Launch { console, game });
                }
            }
        }
        None
    }

    pub fn draw(&self, p: &mut Painter, now: f32, pads: usize) {
        let t = now - self.since;
        p.grad(0.0, 0.0, W, H, pal::BG_TOP(), pal::BG_BOTTOM());
        match &self.screen {
            Screen::Boot => self.draw_boot(p, t),
            Screen::Consoles => self.draw_consoles(p, pads),
            Screen::Games => self.draw_games(p),
            Screen::Insert { console, game, title } => self.draw_insert(p, t, *console, game, title),
            Screen::Options { .. } => self.draw_options(p),
            Screen::Wifi { .. } => self.draw_wifi(p),
            Screen::Keyboard { kb, .. } => self.draw_keyboard(p, kb, t),
            Screen::FirstBoot => Self::draw_first_boot(p),
            Screen::Manual { title, pages, page } => Self::draw_manual(p, title, pages, *page),
            Screen::About { .. } => Self::draw_about(p),
            Screen::RetroAchievements { .. } => self.draw_ra(p),
            Screen::TechInfo { .. } => self.draw_tech(p),
            Screen::InsertCard { back } => self.draw_insert_card(p, now, back.is_none()),
        }
    }

    /// A logo do SixteeN Pi: "SixteeN Pi" em vermelho com a faixa
    /// "RETROCONSOLE SYSTEM" embaixo (PNG embutido, fundo transparente, as
    /// letras da faixa vazadas). Centrada em (cx, cy); em `scale` 1.0 ela tem
    /// 560 px de largura (a tela de boot).
    fn logo(p: &mut Painter, cx: f32, cy: f32, scale: f32) {
        let (w, h) = (LOGO_W * scale, LOGO_W * scale / LOGO_ASPECT);
        p.embedded(icons::LOGO, (cx - w / 2.0).round(), cy - h / 2.0, w, h);
    }

    fn draw_boot(&self, p: &mut Painter, t: f32) {
        // A TV ligando: uma linha clara que abre na vertical.
        if t < POWER_ON_S {
            p.fill(0.0, 0.0, W, H, Color::RGB(0, 0, 0));
            let k = ease(t / POWER_ON_S);
            let h = 3.0 + k * H;
            p.fill(0.0, (H - h) / 2.0, W, h, Color::RGBA(230, 228, 255, (255.0 * (1.0 - k * 0.7)) as u8));
            return;
        }
        Self::logo(p, W / 2.0, 300.0, 1.0);
        // A bolinha girando, com a porcentagem dentro: uma cabeça e o rastro
        // apagando atrás. Entra devagar (o splash do Pi é só a logo, parada).
        let (sx, sy, sr) = (W / 2.0, 456.0, 34.0);
        let fade_in = ((t - POWER_ON_S - 0.15) / 0.3).clamp(0.0, 1.0);
        if fade_in > 0.0 {
            let head = (t - POWER_ON_S) * 6.5;
            let c = pal::SOFT();
            for i in 0..10 {
                let a = head - i as f32 * 0.34;
                let k = 1.0 - i as f32 / 10.0;
                let alpha = (255.0 * k * k * fade_in) as u8;
                p.circle(sx + sr * a.cos(), sy + sr * a.sin(), 5.0 * (0.45 + 0.55 * k), Color::RGBA(c.r, c.g, c.b, alpha));
            }
            let pct = (((t - POWER_ON_S) / (BOOT_S - POWER_ON_S)).clamp(0.0, 1.0) * 100.0).round() as u32;
            let l = pal::LIGHT();
            p.text(&format!("{pct}%"), 22.0, sx, sy - 14.0, Color::RGBA(l.r, l.g, l.b, (255.0 * fade_in) as u8), Align::Center);
        }
        // A curiosidade, que aparece devagar (o splash do Pi é capturado antes).
        let k = ((t - POWER_ON_S - 0.8) / 0.5).clamp(0.0, 1.0);
        if k > 0.0 {
            let (tag, text) = crate::facts::boot_fact(self.boot_fact);
            let fade = |c: Color| Color::RGBA(c.r, c.g, c.b, (255.0 * k) as u8);
            p.text(&format!("Você sabia?  ·  {tag}"), 20.0, W / 2.0, 540.0, fade(pal::LILAC()), Align::Center);
            for (i, line) in wrap(p, text, 28.0, 860.0, 3).iter().enumerate() {
                p.text(line, 28.0, W / 2.0, 578.0 + i as f32 * 38.0, fade(pal::LIGHT()), Align::Center);
            }
        }
        p.text(concat!("v", env!("CARGO_PKG_VERSION")), 18.0, W / 2.0, 676.0, pal::DARK(), Align::Center);
    }

    fn hint(p: &mut Painter, items: &[(&str, &str, Color)], x: f32, y: f32) {
        let mut x = x;
        for (btn, what, col) in items {
            let ink = if *col == pal::SOFT() || *col == pal::LILAC() { pal::INK() } else { pal::WHITE() };
            if btn.chars().count() > 1 {
                // START e SELECT: escritos numa pastilha (como no controle).
                let bw = p.assets.measure(btn, 13.0) + 18.0;
                p.fill(x, y + 2.0, bw, 22.0, *col);
                p.circle(x, y + 13.0, 11.0, *col);
                p.circle(x + bw, y + 13.0, 11.0, *col);
                p.text(btn, 13.0, x + bw / 2.0, y + 5.0, ink, Align::Center);
                x += bw + 20.0;
            } else {
                p.circle(x + 13.0, y + 13.0, 13.0, *col);
                p.text(btn, 16.0, x + 13.0, y + 3.0, ink, Align::Center);
                x += 34.0;
            }
            x += p.text(what, 20.0, x, y, pal::GREY(), Align::Left) + 36.0;
        }
    }

    fn draw_consoles(&self, p: &mut Painter, pads: usize) {
        Self::logo(p, W / 2.0, 76.0, 0.46);
        p.text("Escolha o console", 24.0, 56.0, 46.0, pal::GREY(), Align::Left);
        let pads_txt = match pads {
            0 => "sem controle".to_string(),
            1 => "1 controle".to_string(),
            n => format!("{n} controles"),
        };
        // A hora no canto, grande; os controles logo embaixo.
        if self.clock.is_empty() {
            p.text(&pads_txt, 20.0, W - 56.0, 46.0, pal::GREY(), Align::Right);
        } else {
            p.text(&self.clock, 36.0, W - 56.0, 30.0, pal::LIGHT(), Align::Right);
            p.text(&pads_txt, 18.0, W - 56.0, 80.0, pal::GREY(), Align::Right);
        }

        let n = self.lib.consoles.len().max(1) as f32;
        let col_w = 270.0;
        let x0 = (W - col_w * n) / 2.0;
        for (i, (console, games)) in self.lib.consoles.iter().enumerate() {
            let x = x0 + col_w * i as f32;
            let selected = i == self.console;
            if selected {
                p.frame(x + 8.0, 170.0, col_w - 16.0, 370.0, 3.0, pal::SOFT(), pal::INK());
            }
            // A foto do console (media/consoles/<console>.png); sem foto, o
            // bloco na cor do console.
            let img = self.media_root.join("consoles").join(format!("{}.png", console.dir_name()));
            let (bw, bh) = if selected { (230.0, 190.0) } else { (200.0, 165.0) };
            let (bx, by) = (x + (col_w - bw) / 2.0, 200.0 + (190.0 - bh) / 2.0);
            let shown = if *console == Tab::Extras {
                // Os Extras mostram, no lugar da foto, os consoles que têm dentro.
                self.draw_extras_icons(p, games, bx, by, bw, bh)
            } else {
                p.image(&img, bx, by, bw, bh, 0.0).map(|_| ())
            };
            if shown.is_none() {
                let (top, bottom) = tab_color(*console);
                p.grad(x + 45.0, 215.0, col_w - 90.0, 150.0, top, bottom);
            }
            // A logo do console (media/consoles/<console>_logo.png) no lugar
            // do nome; sem logo, o nome.
            let logo = self.media_root.join("consoles").join(format!("{}_logo.png", console.dir_name()));
            let (lw, lh) = if selected { (col_w - 30.0, 64.0) } else { (col_w - 60.0, 52.0) };
            if p.image(&logo, x + (col_w - lw) / 2.0, 446.0 - lh, lw, lh, 0.0).is_none() {
                let name_c = if selected { pal::WHITE() } else { pal::GREY() };
                p.text(tab_label(*console), 26.0, x + col_w / 2.0, 420.0, name_c, Align::Center);
            }
            let count = if games.len() == 1 { "1 jogo".to_string() } else { format!("{} jogos", games.len()) };
            p.text(&count, 18.0, x + col_w / 2.0, 460.0, pal::DARK(), Align::Center);
        }
        Self::hint(p, &[("A", "entrar", pal::PURPLE()), ("SELECT", "configurações", pal::SOFT())], W / 2.0 - 150.0, 640.0);
    }

    /// As fotos dos consoles que os Extras contêm (na ordem de `Console::ALL`),
    /// lado a lado (1 ou 2) ou em grade 2×2. `None` se nenhuma foto abriu.
    fn draw_extras_icons(&self, p: &mut Painter, games: &[retroplay_domain::Game], x: f32, y: f32, w: f32, h: f32) -> Option<()> {
        let present: Vec<Console> = Console::ALL.into_iter().filter(|c| games.iter().any(|g| g.console == *c)).collect();
        let n = present.len();
        if n == 0 {
            return None;
        }
        let (cols, rows) = match n {
            1 => (1, 1),
            2 => (2, 1),
            _ => (2, 2),
        };
        let (cw, ch) = (w / cols as f32, h / rows as f32);
        let mut any = false;
        for (i, c) in present.iter().enumerate().take(4) {
            let (col, row) = ((i % cols) as f32, (i / cols) as f32);
            let img = self.media_root.join("consoles").join(format!("{}.png", c.dir_name()));
            let pad = 4.0;
            if p.image(&img, x + col * cw + pad, y + row * ch + pad, cw - 2.0 * pad, ch - 2.0 * pad, 0.0).is_some() {
                any = true;
            } else {
                let (top, bottom) = tag_color(*c);
                p.grad(x + col * cw + 14.0, y + row * ch + 14.0, cw - 28.0, ch - 28.0, top, bottom);
                any = true;
            }
        }
        any.then_some(())
    }

    fn draw_options(&self, p: &mut Painter) {
        p.text("Configurações", 30.0, 56.0, 40.0, pal::LIGHT(), Align::Left);
        self.header_address(p);

        let (x, w, row_h) = (260.0, 760.0, 42.0);
        let y0 = 100.0;
        let on_off = |b: bool, on: &str, off: &str| Some((if b { on } else { off }.to_string(), b));
        // A lista rola: a seleção fica sempre à vista.
        let top = self.opt.saturating_sub(OPT_ROWS - 1);
        if top > 0 {
            let (ax, ay) = (x + w + 24.0, y0 + 10.0);
            p.poly(&[(ax, ay), (ax + 9.0, ay + 12.0), (ax - 9.0, ay + 12.0)], pal::GREY());
        }
        if top + OPT_ROWS < Opt::ALL.len() {
            let (ax, ay) = (x + w + 24.0, y0 + OPT_ROWS as f32 * row_h - 22.0);
            p.poly(&[(ax - 9.0, ay), (ax + 9.0, ay), (ax, ay + 12.0)], pal::GREY());
        }
        for (i, opt) in Opt::ALL.iter().enumerate().skip(top).take(OPT_ROWS) {
            let y = y0 + (i - top) as f32 * row_h;
            let selected = i == self.opt;
            if selected {
                p.fill(x, y, w, row_h - 6.0, pal::SEL());
                p.fill(x, y, 4.0, row_h - 6.0, pal::PURPLE());
            }
            let (name, value): (&str, Option<(String, bool)>) = match opt {
                Opt::Network => ("Rede (Wi-Fi, pasta de jogos, SSH)", on_off(self.cfg.network, "ligada", "desligada")),
                Opt::Wifi => (
                    "Wi-Fi",
                    Some(match (self.cfg.network, self.wifi.current()) {
                        (false, _) => ("rede desligada".into(), false),
                        (true, Some(ssid)) => (short(ssid, 22), true),
                        (true, None) => ("não conectado".into(), false),
                    }),
                ),
                Opt::Ssh => ("SSH", on_off(self.cfg.ssh, "ligado", "desligado")),
                Opt::SshPassword => ("Trocar a senha do SSH", None),
                Opt::Aspect => (
                    "Tela do jogo",
                    Some((
                        match self.cfg.aspect {
                            AspectMode::FourThree => "4:3",
                            AspectMode::FourThreeConsole => "4:3 + console",
                            AspectMode::Stretched => "esticada",
                        }
                        .to_string(),
                        true,
                    )),
                ),
                Opt::Theme => (
                    "Tema",
                    Some((
                        match self.cfg.theme {
                            Theme::Nineties => "anos 90",
                            Theme::NinetiesCd => "anos 90 CD",
                            Theme::Eighties => "anos 80",
                        }
                        .to_string(),
                        true,
                    )),
                ),
                Opt::Curve => ("Curva da tela (TV de tubo)", on_off(self.cfg.curve, "ligada", "desligada")),
                Opt::Stats => ("Mostrar FPS e temperatura", on_off(self.cfg.show_stats, "ligado", "desligado")),
                Opt::Zaparoo => ("Modo Zaparoo (só cartão NFC)", on_off(self.cfg.zaparoo_mode, "ligado", "desligado")),
                Opt::RetroAchievements => (
                    "RetroAchievements",
                    Some(match &self.ra.account {
                        Some((u, _)) => (short(u, 16), true),
                        None => ("desconectado".to_string(), false),
                    }),
                ),
                Opt::Rescan => ("Reindexar jogos", None),
                Opt::Update => (
                    "Atualização",
                    Some(match &self.update {
                        UpdState::Off => ("sem endereço".to_string(), false),
                        UpdState::Checking => ("procurando…".to_string(), false),
                        UpdState::UpToDate => (format!("v{} em dia", env!("CARGO_PKG_VERSION")), false),
                        UpdState::Available(m) => (format!("v{} disponível", m.version), true),
                        UpdState::Installing(v) => (format!("instalando v{v}…"), true),
                        UpdState::Installed(v) => (format!("v{v} · reiniciando"), true),
                        UpdState::Failed(_) => ("falhou".to_string(), false),
                    }),
                ),
                Opt::About => ("Sobre", None),
                Opt::TechInfo => ("Informações técnicas", None),
                Opt::PowerOff => (if self.confirm_off && selected { "Aperte A de novo para desligar" } else { "Desligar" }, None),
            };
            let c = if selected { pal::WHITE() } else { pal::LIGHT() };
            p.text(name, 24.0, x + 22.0, y + 5.0, c, Align::Left);
            if let Some((v, on)) = value {
                let vw = p.assets.measure(&v, 20.0) + 24.0;
                let (bg, fg) = if on { (pal::LILAC(), pal::INK()) } else { (pal::DARK(), pal::LIGHT()) };
                p.fill(x + w - 18.0 - vw, y + 4.0, vw, 30.0, bg);
                p.text(&v, 20.0, x + w - 18.0 - vw / 2.0, y + 6.0, fg, Align::Center);
            }
        }
        let ssh_note = format!("ssh retroplay@{}.local · desligado, a pasta de jogos continua.", host_name());
        let note = match Opt::ALL[self.opt] {
            Opt::Network => "Desligada: Wi-Fi, pasta de jogos e SSH param.",
            Opt::Wifi => "Escolha a rede e digite a senha com o controle.",
            Opt::Ssh => ssh_note.as_str(),
            Opt::SshPassword => "Usuário retroplay. Pelo menos 6 caracteres.",
            Opt::Aspect => match self.cfg.aspect {
                AspectMode::FourThreeConsole => "Jogo à esquerda; à direita, o console com o cartucho encaixado.",
                _ => "Vale para todos os consoles.",
            },
            Opt::Theme => match self.cfg.theme {
                Theme::Nineties => "Grafite e os botões do SNES americano.",
                Theme::NinetiesCd => "O PlayStation: os símbolos dos botões e o azul do X.",
                Theme::Eighties => "Preto e cinza do NES, botões vermelhos.",
            },
            Opt::Curve => "Só na imagem do jogo: bordas abauladas e cantos arredondados, como numa TV de tubo.",
            Opt::Stats => "No jogo, pequeno no canto de cima (na barra preta em 4:3).",
            Opt::Zaparoo => "Sem listas: o jogo liga e desliga pelo cartão NFC.",
            Opt::RetroAchievements => "Conquistas no painel do jogo. Entre com usuário e senha.",
            Opt::Rescan => "Lê a pasta de jogos de novo.",
            Opt::Update => match &self.update {
                UpdState::Off if self.cfg.update_url.is_none() => "Ponha o update_url no retroplay.cfg (pela rede ou SSH).",
                UpdState::Off => "Ligue a rede para procurar atualização.",
                UpdState::Available(m) => m.notes.as_deref().unwrap_or("A instala a versão nova e reinicia o sistema."),
                UpdState::Failed(e) => e.as_str(),
                UpdState::UpToDate => "Você já está na versão mais nova. A procura de novo.",
                _ => "Procura e instala a versão nova pela rede.",
            },
            Opt::About => "Versão, créditos e de onde vem cada parte.",
            Opt::TechInfo => "Temperatura, memória, armazenamento, kernel, IP...",
            Opt::PowerOff => "Desliga o SixteeN Pi com segurança.",
        };
        let note = self.note.as_deref().unwrap_or(note);
        p.text(note, 20.0, W / 2.0, y0 + OPT_ROWS as f32 * row_h + 20.0, pal::GREY(), Align::Center);
        Self::hint(p, &[("A", "mudar", pal::PURPLE()), ("B", "voltar", pal::PURPLE())], W / 2.0 - 140.0, 640.0);
    }

    /// A espera do cartão NFC (a tela do modo Zaparoo): a vitrine.
    fn draw_insert_card(&self, p: &mut Painter, now: f32, zaparoo_mode: bool) {
        self.zap_showcase(p, now);
        self.zap_footer(p, now, zaparoo_mode);
    }

    /// O texto de "Lendo o cartão..." ou a última mensagem.
    fn zap_status_line(&self, now: f32) -> Option<String> {
        match (&self.card_reading, &self.card_msg) {
            (Some(since), _) if now - since < 3.5 => {
                let n = ((now - since) * 3.0) as usize % 4;
                Some(format!("Lendo o cartão{}", ".".repeat(n)))
            }
            (_, Some((msg, _))) => Some(msg.clone()),
            _ => None,
        }
    }

    /// Ondas de NFC saindo de (cx, cy): anéis que crescem e somem.
    fn nfc_waves(p: &mut Painter, cx: f32, cy: f32, r0: f32, r1: f32, now: f32, col: Color) {
        for k in 0..3 {
            let t = ((now / 1.8) + k as f32 / 3.0).fract();
            let r = r0 + (r1 - r0) * t;
            let a = ((1.0 - t) * 200.0) as u8;
            ring(p, cx, cy, r, 3.0, Color::RGBA(col.r, col.g, col.b, a));
        }
    }

    fn zap_footer(&self, p: &mut Painter, now: f32, zaparoo_mode: bool) {
        if zaparoo_mode {
            let hold = self.hold_since.map(|s| (now - s) / ZAP_OPTIONS_HOLD_S).unwrap_or(0.0);
            if hold > 0.0 {
                let (bw, by) = (300.0, 618.0);
                p.frame((W - bw) / 2.0, by, bw, 10.0, 1.0, pal::DARK(), pal::INK());
                p.fill((W - bw) / 2.0 + 2.0, by + 2.0, (bw - 4.0) * hold.min(1.0), 6.0, pal::SOFT());
            }
            p.text("Segure START + SELECT por 3 s para as configurações", 16.0, W / 2.0, 664.0, pal::DARK(), Align::Center);
        } else {
            Self::hint(p, &[("B", "voltar", pal::PURPLE()), ("SELECT", "configurações", pal::SOFT())], W / 2.0 - 120.0, 652.0);
        }
    }

    /// A vitrine: as capas dos jogos passando devagar ao fundo, em duas
    /// fileiras em sentidos opostos, escurecidas; no meio uma faixa com o
    /// título, as ondas de NFC, a hora e o status do Zaparoo.
    fn zap_showcase(&self, p: &mut Painter, now: f32) {
        let covers: Vec<std::path::PathBuf> = self
            .lib
            .consoles
            .iter()
            .flat_map(|(c, games)| {
                games.iter().step_by((games.len() / 8).max(1)).map(move |g| {
                    let stem = g.path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
                    self.media_root.join(c.dir_name()).join("cover").join(format!("{stem}.png"))
                })
            })
            .filter(|p| p.is_file())
            .take(14)
            .collect();
        if !covers.is_empty() {
            let (tw, th, gap) = (240.0, 176.0, 22.0);
            let step = tw + gap;
            let total = step * covers.len() as f32;
            for (row, (y, speed, dir)) in [(84.0, 22.0, 1.0f32), (468.0, 16.0, -1.0)].into_iter().enumerate() {
                let off = (now * speed * dir).rem_euclid(total);
                let mut i = 0usize;
                let mut x = -off - step;
                while x < W {
                    let c = &covers[(i + row * 5) % covers.len()];
                    if let Some((sw, sh)) = p.image_size(c, (tw, th)) {
                        p.image_tint(c, x + (tw - sw) / 2.0, y + (th - sh) / 2.0, sw, sh, Color::RGBA(255, 255, 255, 255));
                    }
                    x += step;
                    i += 1;
                }
            }
            // Escurece tudo; embaixo, uma faixa para a dica ler.
            p.fill(0.0, 0.0, W, 720.0, Color::RGBA(10, 10, 14, 170));
            p.fill(0.0, 640.0, W, 80.0, Color::RGBA(10, 10, 14, 220));
        }
        // No alto, a logo do SixteeN Pi numa faixa escura.
        p.fill(0.0, 0.0, W, 72.0, Color::RGBA(10, 10, 14, 235));
        Self::logo(p, W / 2.0, 36.0, 0.26);
        // A faixa do meio.
        p.fill(0.0, 268.0, W, 184.0, Color::RGBA(12, 12, 16, 235));
        p.fill(0.0, 268.0, W, 2.0, pal::PURPLE());
        p.fill(0.0, 450.0, W, 2.0, pal::PURPLE());
        // O selo do Zaparoo no meio das ondas de NFC.
        let (bx, by, br) = (290.0, 360.0, 58.0);
        Self::nfc_waves(p, bx, by, br, br + 30.0, now, pal::LILAC());
        p.embedded(icons::ZAPAROO, bx - br, by - br, 2.0 * br, 2.0 * br);
        p.text("Encoste o cartão", 44.0, 400.0, 300.0, pal::WHITE(), Align::Left);
        let sub = self.zap_status_line(now).unwrap_or_else(|| "no leitor NFC para começar a jogar".to_string());
        p.text(&sub, 24.0, 402.0, 366.0, pal::GREY(), Align::Left);
        if !self.clock.is_empty() {
            p.text(&self.clock, 40.0, W - 70.0, 300.0, pal::LIGHT(), Align::Right);
        }
        // O status do Zaparoo: bolinha verde (conectado) ou vermelha.
        let (state, dot) = if self.zaparoo_online {
            ("Zaparoo conectado", Color::RGB(0x6F, 0xD3, 0x8A))
        } else {
            ("Zaparoo desligado", Color::RGB(0xE0, 0x6B, 0x6B))
        };
        let right = W - 70.0;
        let sw = p.text(state, 18.0, right, 364.0, pal::GREY(), Align::Right);
        p.circle(right - sw - 14.0, 376.0, 6.0, dot);
    }

    fn draw_about(p: &mut Painter) {
        Self::logo(p, W / 2.0, 136.0, 0.6);
        p.text(concat!("Versão ", env!("CARGO_PKG_VERSION")), 20.0, W / 2.0, 220.0, pal::GREY(), Align::Center);
        p.text(
            "NES, Super Nintendo, PlayStation e Mega Drive numa TV de tubo,",
            22.0,
            W / 2.0,
            262.0,
            pal::LIGHT(),
            Align::Center,
        );
        p.text("com o sinal de cada console como era na época.", 22.0, W / 2.0, 292.0, pal::LIGHT(), Align::Center);
        let rows = [
            ("Emuladores", "fceumm, snes9x, pcsx_rearmed e picodrive (libretro)"),
            ("Imagem", "a curva do tubo do SixteeN"),
            ("Cartões NFC", "Zaparoo Core"),
            ("Fonte", "Varela Round (licença OFL)"),
            ("Fotos dos consoles", "Evan-Amos (domínio público)"),
            ("Família", "SixteeN (SNES) e PolystnX (PSX)"),
        ];
        for (i, (k, v)) in rows.iter().enumerate() {
            let y = 350.0 + i as f32 * 34.0;
            p.text(k, 20.0, 520.0, y, pal::GREY(), Align::Right);
            p.text(v, 20.0, 548.0, y, pal::LIGHT(), Align::Left);
        }
        p.text("Projeto pessoal, sem fins comerciais.", 18.0, W / 2.0, 572.0, pal::DARK(), Align::Center);
        Self::hint(p, &[("B", "voltar", pal::PURPLE())], W / 2.0 - 50.0, 640.0);
    }

    fn draw_tech(&self, p: &mut Painter) {
        p.text("Informações técnicas", 30.0, 56.0, 40.0, pal::LIGHT(), Align::Left);
        p.text("atualiza a cada 2 s", 18.0, W - 56.0, 48.0, pal::DARK(), Align::Right);
        for (i, (k, v)) in self.tech.iter().enumerate() {
            let y = 104.0 + i as f32 * 33.0;
            if i % 2 == 0 {
                p.fill(240.0, y - 4.0, 800.0, 32.0, pal::SEL());
            }
            p.text(k, 20.0, 490.0, y, pal::GREY(), Align::Right);
            p.text(&short(v, 52), 20.0, 516.0, y, pal::LIGHT(), Align::Left);
        }
        Self::hint(p, &[("B", "voltar", pal::PURPLE())], W / 2.0 - 50.0, 640.0);
    }

    fn draw_first_boot(p: &mut Painter) {
        Self::logo(p, W / 2.0, 150.0, 0.62);
        p.text("Preparando o SixteeN Pi", 34.0, W / 2.0, 250.0, pal::WHITE(), Align::Center);
        p.text(
            "É a primeira vez ligando. Leva até 2 minutos e o Pi reinicia sozinho.",
            22.0,
            W / 2.0,
            304.0,
            pal::LIGHT(),
            Align::Center,
        );
        p.text("Não desligue nem tire o cartão.", 22.0, W / 2.0, 338.0, pal::LILAC(), Align::Center);

        let (x, y0, step) = (300.0, 410.0, 50.0);
        p.text("Depois que ligar:", 22.0, x, y0 - 2.0, pal::GREY(), Align::Left);
        let steps = [
            "SELECT, Wi-Fi: escolha a rede e digite a senha com o controle.",
            "Copie as ROMs para smb://sixteen-pi.local/sixteen-pi, em roms/<console>.",
            "SELECT, Reindexar jogos.",
            "SSH: retroplay@sixteen-pi.local · senha superpi (troque em SELECT).",
        ];
        for (i, s) in steps.iter().enumerate() {
            let y = y0 + 40.0 + i as f32 * step;
            p.circle(x + 13.0, y + 13.0, 13.0, pal::SEL());
            p.text(&(i + 1).to_string(), 16.0, x + 13.0, y + 3.0, pal::WHITE(), Align::Center);
            p.text(s, 20.0, x + 40.0, y + 1.0, pal::LIGHT(), Align::Left);
        }
    }

    fn header_address(&self, p: &mut Painter) {
        let addr = match (&self.address, self.cfg.network) {
            (_, false) => "rede desligada".to_string(),
            (Some(ip), true) => format!("{}.local · {ip}", host_name()),
            (None, true) => format!("{}.local · sem conexão", host_name()),
        };
        p.text(&addr, 20.0, W - 56.0, 46.0, pal::GREY(), Align::Right);
    }

    fn draw_wifi(&self, p: &mut Painter) {
        p.text("Wi-Fi", 30.0, 56.0, 40.0, pal::LIGHT(), Align::Left);
        self.header_address(p);
        let (x, w, row_h, rows) = (260.0, 760.0, 52.0, 8usize);
        let y0 = 120.0;
        if !self.cfg.network {
            p.text("A rede está desligada. Ligue na linha Rede das configurações.", 24.0, W / 2.0, 320.0, pal::LIGHT(), Align::Center);
        } else if self.wifi.networks.is_empty() {
            let msg = if self.wifi.scanning { "Procurando redes…" } else { "Nenhuma rede encontrada." };
            p.text(msg, 24.0, W / 2.0, 320.0, pal::LIGHT(), Align::Center);
        }
        let top = self.wifi_sel.saturating_sub(rows - 1);
        for (i, net) in self.wifi.networks.iter().enumerate().skip(top).take(rows) {
            let y = y0 + (i - top) as f32 * row_h;
            let selected = i == self.wifi_sel;
            let bg = if selected { pal::SEL() } else { pal::INK() };
            if selected {
                p.fill(x, y, w, row_h - 6.0, pal::SEL());
                p.fill(x, y, 4.0, row_h - 6.0, pal::PURPLE());
            }
            let c = if selected { pal::WHITE() } else { pal::LIGHT() };
            p.text(&short(&net.ssid, 34), 24.0, x + 22.0, y + 8.0, c, Align::Left);
            // Sinal: quatro tracinhos subindo.
            let bx = x + w - 52.0;
            for k in 0..4u8 {
                let h = 8.0 + k as f32 * 6.0;
                let col = if k < net.bars() { pal::SOFT() } else { pal::DARK() };
                p.fill(bx + k as f32 * 9.0, y + 34.0 - h, 6.0, h, col);
            }
            // Cadeado: rede com senha.
            if net.secure {
                let lx = bx - 34.0;
                p.frame(lx + 3.0, y + 10.0, 12.0, 12.0, 2.5, pal::GREY(), bg);
                p.fill(lx, y + 18.0, 18.0, 14.0, pal::GREY());
            }
            if net.active {
                let tw = p.assets.measure("conectado", 18.0) + 20.0;
                let tx = bx - 52.0 - tw;
                p.fill(tx, y + 8.0, tw, 28.0, pal::LILAC());
                p.text("conectado", 18.0, tx + tw / 2.0, y + 10.0, pal::INK(), Align::Center);
            }
        }
        let status = match (&self.wifi.connecting, &self.wifi.status) {
            (Some(ssid), _) => Some(format!("Conectando em {ssid}…")),
            (None, Some(s)) => Some(s.clone()),
            (None, None) if self.wifi.scanning && !self.wifi.networks.is_empty() => Some("Procurando redes…".into()),
            _ => None,
        };
        if let Some(s) = status {
            p.text(&s, 22.0, W / 2.0, y0 + rows as f32 * row_h + 20.0, pal::LIGHT(), Align::Center);
        }
        Self::hint(
            p,
            &[("A", "conectar", pal::PURPLE()), ("X", "procurar", pal::LILAC()), ("B", "voltar", pal::PURPLE())],
            W / 2.0 - 230.0,
            640.0,
        );
    }

    fn draw_keyboard(&self, p: &mut Painter, kb: &Kb, t: f32) {
        let (title, sub) = match kb {
            Kb::WifiPsk(ssid) => ("Senha do Wi-Fi", short(ssid, 30)),
            Kb::SshPassword => ("Nova senha do SSH", "usuário retroplay".to_string()),
            Kb::RaUser => ("Usuário do RetroAchievements", String::new()),
            Kb::RaPass => ("Senha do RetroAchievements", short(&self.ra.user, 30)),
        };
        p.text(title, 30.0, 56.0, 40.0, pal::LIGHT(), Align::Left);
        p.text(&sub, 20.0, W - 56.0, 46.0, pal::GREY(), Align::Right);

        // O campo, com o cursor piscando no fim.
        let (fx, fy, fw, fh) = (260.0, 112.0, 760.0, 64.0);
        p.frame(fx, fy, fw, fh, 2.0, pal::SOFT(), pal::SLOT());
        let shown = self.osk.display();
        let tw = if shown.is_empty() {
            p.text("digite com o controle", 26.0, fx + 36.0, fy + 15.0, pal::DARK(), Align::Left);
            0.0
        } else {
            p.text(&shown, 30.0, fx + 22.0, fy + 13.0, pal::WHITE(), Align::Left)
        };
        if (t * 2.0) as i32 % 2 == 0 {
            p.fill(fx + 24.0 + tw, fy + 14.0, 3.0, 36.0, pal::SOFT());
        }
        if let Some(e) = self.osk_err {
            p.text(e, 20.0, W / 2.0, fy + fh + 12.0, Color::RGB(0xff, 0x9e, 0x9e), Align::Center);
        }

        let (kw, kh, gap) = (64.0, 54.0, 8.0);
        let y0 = 230.0;
        for row in 0..Osk::ROWS {
            let keys = self.osk.row_keys(row);
            let widths: Vec<f32> = keys
                .iter()
                .map(|k| match k {
                    OskKey::Char(_) => kw,
                    OskKey::Space => 220.0,
                    OskKey::Done => 130.0,
                    _ => 120.0,
                })
                .collect();
            let total: f32 = widths.iter().sum::<f32>() + gap * (keys.len() as f32 - 1.0);
            let mut kx = (W - total) / 2.0;
            let ky = y0 + row as f32 * (kh + gap) + if row == 4 { 10.0 } else { 0.0 };
            for (col, (k, w)) in keys.iter().zip(&widths).enumerate() {
                let sel = row == self.osk.row && col == self.osk.col;
                let (border, inside, ink) =
                    if sel { (pal::SOFT(), pal::SOFT(), pal::INK()) } else { (pal::DARK(), pal::INK(), pal::LIGHT()) };
                p.frame(kx, ky, *w, kh, 2.0, border, inside);
                let label = match k {
                    OskKey::Char(c) => c.to_string(),
                    OskKey::Layer => ["ABC", "#?!", "abc"][self.osk.layer].to_string(),
                    OskKey::Space => "espaço".into(),
                    OskKey::Show => (if self.osk.show { "esconder" } else { "ver" }).into(),
                    OskKey::Delete => "apagar".into(),
                    OskKey::Done => "ok".into(),
                };
                let px = if matches!(k, OskKey::Char(_)) { 28.0 } else { 20.0 };
                p.text(&label, px, kx + w / 2.0, ky + (kh - px * 1.25) / 2.0, ink, Align::Center);
                kx += w + gap;
            }
        }
        Self::hint(
            p,
            &[("A", "digitar", pal::PURPLE()), ("B", "apagar", pal::PURPLE()), ("X", "aA#", pal::LILAC()), ("START", "pronto", pal::SOFT())],
            W / 2.0 - 280.0,
            640.0,
        );
    }

    /// O manual: a página inteira à altura da tela (sem ampliar além do
    /// arquivo), com o título e a contagem na lateral. Só a página aberta
    /// fica em memória (o Pi 3 tem 1 GB e um manual passa de cem páginas).
    fn draw_manual(p: &mut Painter, title: &str, pages: &[PathBuf], page: usize) {
        let Some(path) = pages.get(page) else { return };
        // A página aberta e as duas vizinhas ficam na memória; o resto sai.
        let near: Vec<&PathBuf> = [page.checked_sub(1), Some(page), Some(page + 1)]
            .into_iter()
            .flatten()
            .filter_map(|i| pages.get(i))
            .collect();
        if let Some(dir) = path.parent() {
            let keep: Vec<&Path> = near.iter().map(|p| p.as_path()).collect();
            p.assets.evict_images(dir, &keep);
        }
        p.fill(0.0, 0.0, W, H, pal::SLOT());
        let (bw, bh) = (W - 2.0 * 330.0, H - 24.0);
        // Abre numa thread: a tela não trava esperando o JPEG. As vizinhas
        // só começam depois que esta página apareceu.
        match p.image_async(path, 330.0, 12.0, bw, bh) {
            crate::paint::Async::Ready(..) => {
                for n in near.iter().filter(|n| **n != path) {
                    p.prefetch_image(n, bw, bh);
                }
            }
            crate::paint::Async::Loading => {
                p.text("carregando…", 22.0, W / 2.0, H / 2.0 - 14.0, pal::GREY(), Align::Center);
            }
            crate::paint::Async::Missing => {
                p.text("não deu para abrir esta página", 24.0, W / 2.0, H / 2.0 - 14.0, pal::GREY(), Align::Center);
            }
        }
        let label = format!("página {} de {}", page + 1, pages.len());
        p.text(&short(title, 22), 20.0, 24.0, 24.0, pal::WHITE(), Align::Left);
        p.text(&label, 18.0, 24.0, 54.0, pal::GREY(), Align::Left);
        // ◀ ▶ não existem na fonte: as setas são desenhadas.
        let (x, y) = (24.0, 600.0);
        for (i, dir) in [-1.0_f32, 1.0].into_iter().enumerate() {
            let cx = x + 13.0 + i as f32 * 34.0;
            p.circle(cx, y + 13.0, 13.0, pal::PURPLE());
            let tip = cx + dir * 5.0;
            p.poly(&[(tip, y + 13.0), (cx - dir * 4.0, y + 6.0), (cx - dir * 4.0, y + 20.0)], pal::WHITE());
        }
        p.text("página", 20.0, x + 68.0 + 4.0, y, pal::GREY(), Align::Left);
        Self::hint(p, &[("B", "voltar", pal::PURPLE())], 24.0, 652.0);
    }

    fn draw_games(&self, p: &mut Painter) {
        let Some((tab, games)) = self.current() else {
            p.text("Nenhum jogo. Copie ROMs para a pasta de jogos.", 26.0, W / 2.0, 340.0, pal::LIGHT(), Align::Center);
            return;
        };
        let (sel, top) = self.sel.get(&tab).copied().unwrap_or((0, 0));
        // Cabeçalho: faixa clara, cor do plástico do console, para a logo
        // ter contraste. Logo à esquerda e quantos jogos.
        let consoles = self.media_root.join("consoles");
        let count = if games.len() == 1 { "1 jogo".to_string() } else { format!("{} jogos", games.len()) };
        p.grad(0.0, 0.0, W, HEADER_H, pal::LIGHT(), pal::SOFT());
        p.fill(0.0, HEADER_H, W, 2.0, pal::DARK());
        // A logo para fundo claro (`<console>_logo_light.png`) se houver,
        // como a do NES com o vermelho da Nintendo e o texto escuro. Sem
        // ela, logo com branco (PSX) sai toda escura.
        let light = consoles.join(format!("{}_logo_light.png", tab.dir_name()));
        let (logo, tint) = if light.is_file() {
            (light, pal::WHITE())
        } else {
            let t = if matches!(tab, Tab::Console(Console::Nes | Console::Psx)) { pal::INK() } else { pal::WHITE() };
            (consoles.join(format!("{}_logo.png", tab.dir_name())), t)
        };
        let drawn = p
            .image_size(&logo, (220.0, 44.0))
            .and_then(|(lw, _)| p.image_tint(&logo, 48.0, 14.0, lw, 44.0, tint));
        match drawn {
            Some((lx, _, lw, _)) => {
                p.text(&count, 18.0, lx + lw + 16.0, 26.0, pal::INK(), Align::Left);
            }
            None => {
                let header = format!("{} · {}", tab_label(tab), games.len());
                p.text(&header, 20.0, 48.0, 22.0, pal::INK(), Align::Left);
            }
        }

        // Nos Extras a lista mistura consoles: cada linha leva o nome do seu.
        let tagged = tab == Tab::Extras;
        for (row, g) in games.iter().enumerate().skip(top).take(LIST_ROWS) {
            let y = LIST_TOP + (row - top) as f32 * ROW_H;
            let selected = row == sel;
            if selected {
                p.fill(36.0, y, LIST_W - 36.0, ROW_H, pal::SEL());
                p.fill(36.0, y, 4.0, ROW_H, pal::PURPLE());
            }
            let c = if selected { pal::WHITE() } else { pal::LIGHT() };
            // Nome longo: corta com reticências para caber na coluna.
            let tag_w = if tagged { 120.0 } else { 0.0 };
            let max_w = LIST_W - 36.0 - 28.0 - tag_w;
            let mut name = g.title.clone();
            if p.assets.measure(&name, 20.0) > max_w {
                while !name.is_empty() && p.assets.measure(&format!("{name}…"), 20.0) > max_w {
                    name.pop();
                }
                name = format!("{}…", name.trim_end());
            }
            p.text(&name, 20.0, 50.0, y + 3.0, c, Align::Left);
            if tagged {
                let tc = if selected { pal::LIGHT() } else { pal::GREY() };
                p.text(&short(label(g.console), 12), 16.0, LIST_W - 28.0, y + 6.0, tc, Align::Right);
            }
        }

        // Capa à direita, 1:1, nunca ampliada, presa no topo da lista com
        // sombra. Embaixo, com um filete roxo: o título, ano e editora, e
        // região, nota e tempo para zerar, alinhados à esquerda da capa.
        let col_x = LIST_W + 24.0;
        let col_w = W - 36.0 - col_x;
        if let Some(g) = games.get(sel) {
            let stem = g.path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            let console = g.console;
            let cover = self.media_root.join(console.dir_name()).join("cover").join(format!("{stem}.png"));
            let (iw, ih) = p.image_size(&cover, COVER).unwrap_or(COVER);
            let user = self.infos.get(&console).and_then(|t| t.get(&g.path));
            let info = retroplay_domain::infodb::game_info(console, &g.path, user);
            let x = (col_x + col_w / 2.0 - iw / 2.0).round();
            let y = LIST_TOP + 8.0;
            // Moldura igual nos quatro lados (um filete claro por fora e o
            // preto do slot), e uma sombra curta só embaixo.
            const B: f32 = 7.0;
            p.fill(x - B, y + ih + B, iw + 2.0 * B, 8.0, Color::RGBA(0, 0, 0, 70));
            p.frame(x - B, y - B, iw + 2.0 * B, ih + 2.0 * B, 1.0, pal::SEL(), pal::SLOT());
            if p.image(&cover, x, y, iw, ih, 0.0).is_none() {
                p.frame(x, y, iw, ih, 2.0, pal::DARK(), pal::INK());
                p.text(&short(&g.title, 30), 28.0, x + iw / 2.0, y + ih / 2.0 - 18.0, pal::GREY(), Align::Center);
            }
            // O filete e os textos alinhados com a borda de fora da moldura.
            let x = x - B;
            let ty = y + ih + B + 20.0;
            p.fill(x, ty, 4.0, 90.0, pal::PURPLE());
            p.text(&short(&g.title, 34), 24.0, x + 18.0, ty - 2.0, pal::WHITE(), Align::Left);
            let first = info
                .as_ref()
                .map(|i| [i.year.clone(), i.publisher.clone()].into_iter().flatten().collect::<Vec<_>>().join(" · "))
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| label(console).to_string());
            p.text(&short(&first, 46), 18.0, x + 18.0, ty + 34.0, pal::GREY(), Align::Left);
            let segs = info.as_ref().map(info_segs).unwrap_or_default();
            if !segs.is_empty() {
                let w = info_width(p, &segs, 18.0);
                info_row(p, &segs, 18.0, x + 18.0 + w / 2.0, ty + 62.0, pal::GREY());
            }
        }
        Self::hint(
            p,
            &[("A", "jogar", pal::PURPLE()), ("B", "voltar", pal::PURPLE()), ("SELECT", "configurações", pal::SOFT())],
            LIST_W + 40.0,
            652.0,
        );
        let has_manual = self
            .current()
            .and_then(|(_, g)| g.get(sel).and_then(|g| self.manual_of(g.console, &g.path)))
            .is_some();
        if has_manual {
            Self::hint(p, &[("Y", "manual", pal::PURPLE())], LIST_W + 40.0, 616.0);
        }
    }

    fn draw_insert(&self, p: &mut Painter, t: f32, console: Console, game: &Path, title: &str) {
        let user = self.infos.get(&console).and_then(|t| t.get(game));
        draw_insert_screen(p, &self.media_root, t, console, game, title, &insert_sub(user, console, game));
    }
}

/// "Ano · editora" do jogo, para a tela de "insira" (vazio sem infos).
pub fn insert_sub(user: Option<&retroplay_domain::info::GameInfo>, console: Console, game: &Path) -> String {
    retroplay_domain::infodb::game_info(console, game, user)
        .map(|i| [i.year, i.publisher].into_iter().flatten().collect::<Vec<_>>().join(" · "))
        .unwrap_or_default()
}

/// A mídia entrando (cartucho no slot ou CD no prato), `t` segundos depois
/// de escolher o jogo. Também usada pelo jogo enquanto o PSX ainda está com
/// a tela preta, para o CD seguir girando até a BIOS aparecer.
pub fn draw_insert_screen(p: &mut Painter, media_root: &Path, t: f32, console: Console, game: &Path, title: &str, sub: &str) {
    Menu::draw_insert_art(p, media_root, t, console, game, title, sub);
}

impl Menu {
    fn draw_insert_art(p: &mut Painter, media_root: &Path, t: f32, console: Console, game: &Path, title: &str, sub: &str) {
        // No alto, a logo do sistema, pequena.
        Self::logo(p, W / 2.0, 44.0, 0.26);
        let art = media_art(media_root, console, game);
        // A capa do jogo à esquerda e o cartucho (ou o CD) entrando à direita;
        // sem capa, o cartucho fica sozinho no meio.
        let stem = game.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        let cover = media_root.join(console.dir_name()).join("cover").join(format!("{stem}.png"));
        let cover_size = p.image_size(&cover, (500.0, 400.0));
        let mid_y = 310.0;
        let cx = if cover_size.is_some() { 930.0 } else { W / 2.0 };
        if let Some((iw, ih)) = cover_size {
            let (x, y) = ((360.0 - iw / 2.0).round(), (mid_y - ih / 2.0).round());
            const B: f32 = 7.0;
            p.fill(x - B, y + ih + B, iw + 2.0 * B, 8.0, Color::RGBA(0, 0, 0, 70));
            p.frame(x - B, y - B, iw + 2.0 * B, ih + 2.0 * B, 1.0, pal::SEL(), pal::SLOT());
            p.image(&cover, x, y, iw, ih, 0.0);
        }
        let (cw, ch) = (CARTRIDGE_BOX.0 as f32, CARTRIDGE_BOX.1 as f32);
        // SNES entra 50% no slot; NES e Genesis, 40%.
        let depth = if console == Console::Snes { 0.5 } else { 0.4 };
        let (gw, gh) = match console {
            Console::Nes => (cw * 0.62, cw * 0.69),
            Console::Genesis => (cw * 0.78, cw * 0.62),
            _ => (cw, ch),
        };
        // A foto do cartucho: o do SNES é deitado; o do NES é em pé e
        // ganha uma caixa mais alta para não ficar miúdo.
        let (pw, ph) = if console == Console::Nes { (cw, 360.0) } else { (cw, ch) };
        let h = match &art {
            MediaArt::Photo(path) => p.image_size(path, (pw, ph)).map(|(_, ih)| ih).unwrap_or(ph),
            MediaArt::Generic { .. } => gh,
        };
        match console.media() {
            Media::Cartridge => {
                // A parte do cartucho que sobra fora do slot e o slot ficam
                // centrados na altura da capa.
                let visible = h * (1.0 - depth);
                let slot_y = mid_y + visible / 2.0;
                let k = ease((t - 0.25) / 1.1);
                let y = slot_y - h + k * depth * h;
                p.clip(Some((0.0, 0.0, W, slot_y + 2.0)));
                match &art {
                    MediaArt::Photo(path) => {
                        if p.image(path, cx - pw / 2.0, y, pw, h, 0.0).is_none() {
                            Self::generic_cart(p, console, None, title, cx - gw / 2.0, y, gw, gh);
                        }
                    }
                    MediaArt::Generic { label } => {
                        Self::generic_cart(p, console, label.as_deref(), title, cx - gw / 2.0, y, gw, gh);
                    }
                }
                p.clip(None);
                // O mesmo slot da tela "Insira um cartucho": fino.
                let sw = if cover_size.is_some() { W * 0.3 } else { W * 0.4 };
                p.frame(cx - sw / 2.0, slot_y, sw, 20.0, 3.0, pal::GREY(), pal::SLOT());
            }
            Media::Disc => {
                let dw = DISC_BOX.0 as f32;
                let cy = mid_y;
                p.circle(cx, cy, dw / 2.0 + 26.0, Color::RGB(0x8e, 0x8c, 0x96));
                p.circle(cx, cy, dw / 2.0 + 18.0, Color::RGB(0x2a, 0x29, 0x30));
                // Primeiro o CD desce parado até encaixar no prato; só
                // depois gira, acelerando como o drive.
                let k = ease(t / DISC_DROP_S);
                let scale = 1.18 - 0.18 * k;
                let y = cy - (1.0 - k) * 240.0;
                let spin = disc_spin(t - DISC_DROP_S - 0.1) as f64;
                let s = dw * scale;
                let shown = match &art {
                    MediaArt::Photo(path) => p.image_scaled(path, DISC_BOX, cx, y, scale, spin),
                    MediaArt::Generic { .. } => false,
                };
                if !shown {
                    p.circle(cx, y, s / 2.0, Color::RGB(0xd0, 0xd2, 0xdc));
                    p.circle(cx, y, s / 2.0 - 6.0, Color::RGB(0x30, 0x2e, 0x3a));
                    p.text(title, 22.0, cx, y - 60.0, pal::LIGHT(), Align::Center);
                    p.circle(cx, y, s * 0.09, Color::RGB(0x0c, 0x0b, 0x10));
                }
            }
        }
        // O nome e, embaixo, console, ano e editora, centrados na tela.
        p.text(&short(title, 48), 34.0, W / 2.0, 536.0, pal::LIGHT(), Align::Center);
        let line = if sub.is_empty() { label(console).to_string() } else { format!("{}  ·  {sub}", label(console)) };
        p.text(&short(&line, 60), 20.0, W / 2.0, 584.0, pal::GREY(), Align::Center);
        // "Carregando…" e uma barra que corre (não há como saber quanto falta,
        // então ela não finge uma porcentagem).
        p.text("Carregando…", 20.0, W / 2.0, 628.0, pal::LILAC(), Align::Center);
        let (bw, bx, by) = (360.0, (W - 360.0) / 2.0, 668.0);
        p.fill(bx, by, bw, 6.0, Color::RGB(0x34, 0x32, 0x3f));
        let seg = bw * 0.3;
        let pos = (t * 0.7).fract();
        let x0 = bx + (bw + seg) * pos - seg;
        let (l, r) = (x0.max(bx), (x0 + seg).min(bx + bw));
        if r > l {
            p.fill(l, by, r - l, 6.0, pal::LILAC());
        }
    }

    /// Cartucho genérico no formato do console, com a capa como etiqueta.
    #[allow(clippy::too_many_arguments)]
    fn generic_cart(p: &mut Painter, console: Console, label: Option<&Path>, title: &str, x: f32, y: f32, w: f32, h: f32) {
        let shell = match console {
            Console::Genesis => Color::RGB(0x1c, 0x1c, 0x1f),
            Console::Nes => Color::RGB(0xa9, 0xa7, 0xa4),
            _ => pal::GREY(),
        };
        p.fill(x, y, w, h, shell);
        if console == Console::Nes {
            let mut gy = y + h * 0.68;
            while gy < y + h - 4.0 {
                p.fill(x, gy, w, 2.0, Color::RGB(0x8e, 0x8c, 0x98));
                gy += 8.0;
            }
        }
        let (lx, ly, lw, lh) = (x + w * 0.09, y + h * 0.1, w * 0.82, h * 0.52);
        let has = label.is_some_and(|l| p.image_fill(l, lx, ly, lw, lh));
        if !has {
            p.fill(lx, ly, lw, lh, pal::SEL());
            p.text(title, 20.0, lx + lw / 2.0, ly + lh / 2.0 - 12.0, pal::WHITE(), Align::Center);
        }
    }
}

/// Onde começam as linhas vivas do painel (relógio, tempo jogando) e as de
/// baixo do console (FPS, temperatura, CPU, RAM e "salvo às"), em 720p.
pub const PANEL_LIVE_Y: f32 = 14.0;
pub const PANEL_STATS_Y: f32 = 658.0;
/// A borda esquerda útil da barra da direita.
pub const PANEL_X: f32 = 978.0;
/// A largura útil da barra da direita.
pub const PANEL_W: f32 = 284.0;

/// Quebra `text` em linhas de até `max_w` px (no máximo `max` linhas; a
/// última leva reticências se sobrar).
fn wrap(p: &mut Painter, text: &str, px: f32, max_w: f32, max: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    for word in text.split_whitespace() {
        let try_line = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
        if p.assets.measure(&try_line, px) <= max_w || cur.is_empty() {
            cur = try_line;
        } else {
            lines.push(std::mem::take(&mut cur));
            cur = word.to_string();
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    if lines.len() > max {
        lines.truncate(max);
        let last = lines.last_mut().unwrap();
        while !last.is_empty() && p.assets.measure(&format!("{last}…"), px) > max_w {
            last.pop();
        }
        last.push('…');
    }
    lines
}

/// A parte de cima da barra do "4:3 + console": a logo do jogo (ou o nome
/// grande), o nome, ano e editora, região, nota, tempo para zerar e os
/// controles que valem no jogo.
/// A seção de conquistas do painel do console: o resumo, os ícones e,
/// por alguns segundos depois de ganhar uma, o aviso no lugar deles.
pub struct RaPanel {
    /// Ganhas, total, pontos ganhos, pontos no total.
    pub summary: (usize, usize, u32, u32),
    /// Até 6 ícones: (arquivo, ganha). As ganhas primeiro.
    pub badges: Vec<(Option<PathBuf>, bool)>,
    /// A que acabou de sair: (título, descrição, pontos, ícone).
    pub unlock: Option<(String, String, u32, Option<PathBuf>)>,
}

/// Devolve o y logo abaixo da seção.
fn draw_ra_section(p: &mut Painter, x: f32, y: f32, w: f32, ra: &RaPanel) -> f32 {
    let (got, total, pts, all_pts) = ra.summary;
    let mut y = y + 6.0;
    p.fill(x, y, w, 1.0, pal::SEL());
    y += 10.0;
    p.text("Conquistas", 15.0, x + 4.0, y, pal::SOFT(), Align::Left);
    p.text(&format!("{got} de {total} · {pts} / {all_pts} pts"), 14.0, x + w - 4.0, y + 1.0, pal::GREY(), Align::Right);
    y += 24.0;
    if let Some((title, desc, points, badge)) = &ra.unlock {
        p.fill(x, y, w, 60.0, pal::PURPLE());
        p.fill(x + 2.0, y + 2.0, w - 4.0, 56.0, pal::INK());
        if let Some(b) = badge {
            p.image(b, x + 8.0, y + 6.0, 48.0, 48.0, 0.0);
        }
        p.text("Conquista desbloqueada!", 13.0, x + 66.0, y + 6.0, pal::LILAC(), Align::Left);
        p.text(&short(title, 26), 17.0, x + 66.0, y + 22.0, pal::WHITE(), Align::Left);
        p.text(&format!("+{points} pts"), 13.0, x + w - 10.0, y + 42.0, pal::SOFT(), Align::Right);
        p.text(&short(desc, 30), 12.0, x + 66.0, y + 42.0, pal::GREY(), Align::Left);
        return y + 66.0;
    }
    let (sz, gap) = (40.0, (w - 6.0 * 40.0) / 5.0);
    for (i, (path, earned)) in ra.badges.iter().take(6).enumerate() {
        let bx = x + i as f32 * (sz + gap);
        match path {
            Some(b) => {
                // O ícone "_lock" já vem cinza; sem ele, o normal escurecido.
                let tint = if *earned || b.to_string_lossy().ends_with("_lock.png") {
                    Color::RGB(255, 255, 255)
                } else {
                    Color::RGB(90, 90, 100)
                };
                p.image_tint(b, bx, y, sz, sz, tint);
            }
            None => p.fill(bx, y, sz, sz, pal::SEL()),
        }
    }
    y += sz + 8.0;
    p.fill(x, y, w, 5.0, pal::SEL());
    if all_pts > 0 {
        p.fill(x, y, w * pts as f32 / all_pts as f32, 5.0, pal::PURPLE());
    }
    y + 12.0
}

fn draw_game_card(p: &mut Painter, media_root: &Path, console: Console, game: &Path, zaparoo_mode: bool, ra: Option<&RaPanel>) {
    let (x, w) = (PANEL_X, PANEL_W);
    let cx = x + w / 2.0;
    let stem = game.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    let base = media_root.join(console.dir_name());
    let user = InfoTable::load(&base.join("infos"));
    let info = retroplay_domain::infodb::game_info(console, game, user.get(game)).unwrap_or_default();
    let title = retroplay_domain::library::display_title(game);

    // Abaixo da linha viva (hora e tempo jogando).
    let mut y = 76.0;
    let logo = base.join("logo").join(format!("{stem}.png"));
    match p.image(&logo, x, y, w, LOGO_H, 0.0) {
        // Com logo: o nome embaixo dela, em até duas linhas.
        Some((_, ly, _, lh)) => {
            y = ly + lh + 14.0;
            for line in wrap(p, &title, 20.0, w, 2) {
                p.text(&line, 20.0, cx, y, pal::LIGHT(), Align::Center);
                y += 26.0;
            }
        }
        // Sem logo: o nome grande no lugar dela.
        None => {
            for line in wrap(p, &title, 30.0, w, 3) {
                p.text(&line, 30.0, cx, y, pal::WHITE(), Align::Center);
                y += 38.0;
            }
            y += 8.0;
        }
    }
    let sub = [info.year.clone(), info.publisher.clone()].into_iter().flatten().collect::<Vec<_>>().join(" · ");
    if !sub.is_empty() {
        p.text(&short(&sub, 34), 17.0, cx, y + 2.0, pal::GREY(), Align::Center);
        y += 30.0;
    }

    // A região e, logo abaixo, as conquistas (se a conta do RetroAchievements
    // estiver conectada).
    if let Some(r) = &info.region {
        y += 6.0;
        p.text("Região", 16.0, x + 4.0, y, pal::GREY(), Align::Left);
        p.text(r, 16.0, x + w - 4.0, y, pal::LIGHT(), Align::Right);
        y += 24.0;
    }
    if let Some(ra) = ra {
        y = draw_ra_section(p, x, y, w, ra);
    }

    // Os controles que valem aqui.
    y = y.max(330.0) + 8.0;
    p.fill(x, y, w, 1.0, pal::SEL());
    y += 12.0;
    p.text("Controles", 15.0, x + 4.0, y, pal::SOFT(), Align::Left);
    y += 24.0;
    let lines: &[(&str, &str)] = if zaparoo_mode {
        &[("Tirar o cartão", "fecha o jogo"), ("Mesmo cartão", "volta ao jogo"), ("R + SELECT (3 s)", "reinicia")]
    } else {
        &[("L + R + START + SELECT", "sai"), ("R + SELECT (3 s)", "reinicia")]
    };
    for (k, v) in lines {
        p.text(k, 15.0, x + 4.0, y, pal::GREY(), Align::Left);
        p.text(v, 15.0, x + w - 4.0, y, pal::LIGHT(), Align::Right);
        y += 22.0;
    }
}

/// O nome do Pi na rede (`<nome>.local`), lido de `/etc/hostname` uma vez.
/// As instalações novas usam `sixteen-pi`; as de antes do nome novo seguem
/// `retroplay`, e a tela mostra o que o Pi tem de verdade. Fora do Pi (Mac,
/// capturas), `sixteen-pi`.
fn host_name() -> &'static str {
    static NAME: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    NAME.get_or_init(|| {
        let from_file = if cfg!(target_os = "linux") { std::fs::read_to_string("/etc/hostname").ok() } else { None };
        from_file
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "sixteen-pi".to_string())
    })
}

/// A altura máxima da logo do jogo no painel do console (deixa espaço
/// para as conquistas embaixo dos controles).
const LOGO_H: f32 = 80.0;

/// A largura da logo do SixteeN Pi em `scale` 1.0 e a proporção do PNG
/// embutido (`icons::LOGO`, 1024×375).
const LOGO_W: f32 = 560.0;
const LOGO_ASPECT: f32 = 1024.0 / 375.0;

/// A logo gravada na base do console (a etiqueta do slot): "SixteeN Pi"
/// numa cor só, alinhado à esquerda a partir de `x`, com altura `h`. Como a
/// marca impressa no plástico do console do SixteeN.
fn slot_tag(p: &mut Painter, x: f32, cy: f32, h: f32, c: Color) {
    let px = h * 0.9;
    p.text("SixteeN Pi", px, x, cy - px * 0.62, c, Align::Left);
}

/// "4:3 + console": a barra da direita (x de 960 a 1280 em 720p) com o
/// console visto de frente e o cartucho do jogo encaixado, parado, como o
/// painel do SixteeN: um bloco largo e baixo (altura ~55% da largura), a
/// base de plástico em 40% dele com a borda escura embaixo, a boca preta do
/// slot com moldura no topo da base, o cartucho em pé ocupando o espaço
/// acima com 50% (SNES) ou 40% (NES, Mega Drive) para dentro, e a logo do
/// SixteeN Pi gravada na face da base. No PSX, a tampa aberta com o CD.
/// Desenhado uma vez por jogo, numa textura.
pub fn draw_console_panel(
    p: &mut Painter,
    media_root: &Path,
    console: Console,
    game: &Path,
    zaparoo_mode: bool,
    ra: Option<&RaPanel>,
) {
    draw_game_card(p, media_root, console, game, zaparoo_mode, ra);
    let rgb = |c: (u8, u8, u8)| Color::RGB(c.0, c.1, c.2);
    // O slot do SNES (as cores do SixteeN) em todos os consoles.
    let (shell, edge, bezel, tag) = ((188, 182, 170), (146, 140, 128), (134, 128, 117), (140, 136, 128));
    let g = SlotGeom::new();
    let title = retroplay_domain::library::display_title(game);
    let art = media_art(media_root, console, game);

    if console.media() == Media::Disc {
        // O CD em pé no slot. Com foto, ele gira e é desenhado a cada
        // quadro pelo jogo (`disc_in_slot`); sem foto, um CD genérico fixo.
        if matches!(art, MediaArt::Generic { .. }) {
            let (cx, cy, d) = disc_in_slot();
            p.clip(Some(g.disc_clip()));
            p.circle(cx, cy, d / 2.0, Color::RGB(0xd0, 0xd2, 0xdc));
            p.circle(cx, cy, d * 0.47, Color::RGB(0x30, 0x2e, 0x3a));
            p.circle(cx, cy, d * 0.06, Color::RGB(0x0c, 0x0b, 0x10));
            p.clip(None);
        }
    } else {
        // O cartucho: tão largo quanto cabe acima da base (98% da largura
        // ou a altura livre), com parte dele dentro do console.
        let depth = if console == Console::Snes { 0.5 } else { 0.4 };
        let room = g.my - g.top - 2.0;
        let (aw, ah) = match (&art, console) {
            (MediaArt::Photo(_), _) | (_, Console::Snes) => (CARTRIDGE_BOX.0 as f32, CARTRIDGE_BOX.1 as f32),
            (_, Console::Nes) => (0.62, 0.69),
            _ => (0.78, 0.62),
        };
        let scale = (g.w * 0.98 / aw).min(room / (ah * (1.0 - depth)));
        let (w, h) = (aw * scale, ah * scale);
        let (cx, cy) = (g.x + (g.w - w) / 2.0, g.my + depth * h - h);
        p.clip(Some((g.x, g.top - 4.0, g.w, g.my - (g.top - 4.0))));
        match &art {
            MediaArt::Photo(path) => {
                p.image(path, cx, cy, w, h, 0.0);
            }
            MediaArt::Generic { label: cover } => Menu::generic_cart(p, console, cover.as_deref(), &title, cx, cy, w, h),
        }
        p.clip(None);
    }

    // A base por cima do pé do cartucho: plástico, borda, moldura, boca.
    p.fill(g.x, g.base_y, g.w, g.base_h, rgb(shell));
    p.fill(g.x, g.bottom - 3.0, g.w, 3.0, rgb(edge));
    p.fill(g.mx - 1.0, g.my - 1.0, g.mw + 2.0, g.mh + 2.0, rgb(bezel));
    p.fill(g.mx, g.my, g.mw, g.mh, pal::SLOT());
    // A etiqueta: a logo gravada na faixa entre a boca e a borda.
    let (zone_top, zone_bottom) = (g.my + g.mh + 8.0, g.bottom - 6.0);
    let th = (zone_bottom - zone_top).min(40.0) * 0.8;
    slot_tag(p, g.x + 12.0, (zone_top + zone_bottom) / 2.0, th, rgb(tag));
}

/// A geometria do console da barra (em 720p): o bloco do SixteeN, largo e
/// baixo, com a base em 40% e a boca do slot no topo da base.
pub struct SlotGeom {
    pub x: f32,
    pub w: f32,
    pub top: f32,
    pub bottom: f32,
    pub base_y: f32,
    pub base_h: f32,
    pub mx: f32,
    pub my: f32,
    pub mw: f32,
    pub mh: f32,
}

impl SlotGeom {
    pub fn new() -> SlotGeom {
        let (x, w, bottom) = (960.0 + 18.0, 320.0 - 36.0, 646.0);
        let bh = w * 0.55;
        let base_h = bh * 0.40;
        let base_y = bottom - base_h;
        SlotGeom {
            x,
            w,
            top: bottom - bh,
            bottom,
            base_y,
            base_h,
            mx: x + 4.0,
            my: base_y + 2.0,
            mw: w - 8.0,
            mh: 2.0_f32.min(base_h - 2.0),
        }
    }
}

/// O CD em pé no slot (PSX): centro e diâmetro em 720p. Largo, 92% do
/// slot; metade dele fica para dentro do console, como o cartucho do SNES,
/// e a de cima avança no espaço livre acima do bloco.
pub fn disc_in_slot() -> (f32, f32, f32) {
    let g = SlotGeom::new();
    (g.x + g.w / 2.0, g.my, g.w * 0.92)
}

impl SlotGeom {
    /// A área acima da boca onde o CD aparece: o que entra no console some
    /// daqui para baixo.
    pub fn disc_clip(&self) -> (f32, f32, f32, f32) {
        let (_, cy, d) = disc_in_slot();
        let top = cy - d / 2.0 - 2.0;
        (self.x, top, self.w, self.my - top)
    }
}

#[cfg(test)]
mod tests {
    //! O caminho do menu sem tela nem controle: boot → console → lista →
    //! mídia entrando → jogo, com os botões chegando como no loop real.
    use super::*;
    use retroplay_domain::Game;

    #[test]
    fn ra_login_needs_both_fields_and_never_keeps_the_password() {
        let mut m = Menu::new(Library::default(), Path::new("/nada"), 0.0);
        m.go(Screen::RetroAchievements { back: Box::new(Screen::Consoles) }, 1.0);
        m.ra.sel = 2;
        // Sem usuário e senha: não tenta.
        assert!(tap(&mut m, Joypad::A, 1.1).is_none());
        m.ra.user = "jogador".into();
        m.ra.pass = "segredo".into();
        match tap(&mut m, Joypad::A, 1.2) {
            Some(Action::RaLogin { user, password }) => assert_eq!((user.as_str(), password.as_str()), ("jogador", "segredo")),
            _ => panic!("A em Entrar deveria pedir o login"),
        }
        // A senha sai da tela assim que vai para o login.
        assert!(m.ra.pass.is_empty() && m.ra.busy);
        m.ra_logged(Err("Invalid user/password combination.".into()));
        assert!(!m.ra.busy && m.ra.account.is_none());
        m.ra_logged(Ok(crate::ra::Account { user: "jogador".into(), token: "t".into(), points: 10 }));
        assert_eq!(m.ra.account, Some(("jogador".to_string(), 10)));
        // X sai da conta.
        assert!(matches!(tap(&mut m, Joypad::X, 1.3), Some(Action::RaLogout)));
        assert!(m.ra.account.is_none());
    }

    #[test]
    fn disc_waits_then_spins_up() {
        assert_eq!(disc_spin(-0.5), 0.0);
        assert_eq!(disc_spin(0.0), 0.0);
        // Acelerando: o segundo trecho igual anda mais que o primeiro.
        let (a, b) = (disc_spin(0.2), disc_spin(0.4) - disc_spin(0.2));
        assert!(a > 0.0 && b > a);
        // Na rotação cheia, contínuo e constante.
        let end = disc_spin(DISC_SPINUP_S);
        assert!((disc_spin(DISC_SPINUP_S + 1.0) - end - DISC_RPM_DEG).abs() < 1e-3);
    }

    fn game(console: Console, title: &str) -> Game {
        Game { console, path: PathBuf::from(format!("/j/{}/{title} (USA).zip", console.dir_name())), title: title.to_string() }
    }

    fn lib(consoles: &[Console], n: usize) -> Library {
        let names = ["Aladdin", "Alien 3", "Batman", "Biker Mice", "Contra", "Donkey Kong", "F-Zero", "Final Fight"];
        Library {
            consoles: consoles
                .iter()
                .map(|c| {
                    let games = (0..n).map(|i| game(*c, &format!("{} {i:02}", names[i % names.len()]))).collect();
                    (Tab::Console(*c), games)
                })
                .collect(),
        }
    }

    fn sorted(mut l: Library) -> Library {
        for (_, g) in &mut l.consoles {
            g.sort_by_key(|g| g.title.to_lowercase());
        }
        l
    }

    const NONE: Joypad = Joypad(0);

    /// Aperta e solta um botão; devolve a ação, se houver.
    fn tap(m: &mut Menu, bit: u16, now: f32) -> Option<Action> {
        let a = m.update(Joypad(bit), Joypad(bit), now);
        let b = m.update(NONE, NONE, now + 0.01);
        a.or(b)
    }

    fn sel(m: &Menu) -> usize {
        let c = m.lib.consoles[m.console].0;
        m.sel.get(&c).map(|s| s.0).unwrap_or(0)
    }

    #[test]
    fn y_opens_the_manual_and_pages_turn() {
        let root = std::env::temp_dir().join(format!("retroplay-menu-manual-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mut m = Menu::new(sorted(lib(&[Console::Snes], 2)), &root, 0.0);
        let g = m.lib.consoles[0].1[0].path.clone();
        let stem = g.file_stem().unwrap().to_str().unwrap().to_string();
        m.update(NONE, NONE, BOOT_S + 0.01);
        assert_eq!(m.screen, Screen::Games);
        // Sem manual, Y não faz nada.
        tap(&mut m, Joypad::Y, 5.0);
        assert_eq!(m.screen, Screen::Games);
        m.manuals.borrow_mut().clear();
        let dir = root.join("snes/manual").join(&stem);
        std::fs::create_dir_all(&dir).unwrap();
        for n in ["001.jpg", "002.jpg"] {
            std::fs::write(dir.join(n), b"").unwrap();
        }
        tap(&mut m, Joypad::Y, 5.1);
        assert!(matches!(&m.screen, Screen::Manual { page: 0, pages, .. } if pages.len() == 2));
        tap(&mut m, Joypad::RIGHT, 5.2);
        tap(&mut m, Joypad::RIGHT, 5.3); // não passa da última
        assert!(matches!(&m.screen, Screen::Manual { page: 1, .. }));
        tap(&mut m, Joypad::LEFT, 5.4);
        assert!(matches!(&m.screen, Screen::Manual { page: 0, .. }));
        tap(&mut m, Joypad::B, 5.5);
        assert_eq!(m.screen, Screen::Games);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn extras_tab_lists_other_cores_and_launches_each_with_its_own_console() {
        let lib = Library {
            consoles: vec![
                (Tab::Console(Console::Snes), vec![game(Console::Snes, "Super Metroid")]),
                (Tab::Extras, vec![game(Console::Gb, "Tetris"), game(Console::Nes, "Zelda")]),
            ],
        };
        let mut m = Menu::new(lib, Path::new("/nada"), 0.0);
        m.update(NONE, NONE, BOOT_S + 0.01);
        assert_eq!(m.screen, Screen::Consoles);
        tap(&mut m, Joypad::RIGHT, 5.0);
        assert_eq!(m.lib.consoles[m.console].0, Tab::Extras);
        tap(&mut m, Joypad::A, 5.1);
        assert_eq!(m.screen, Screen::Games);
        tap(&mut m, Joypad::DOWN, 5.2);
        tap(&mut m, Joypad::A, 5.3);
        assert!(matches!(&m.screen, Screen::Insert { console: Console::Nes, title, .. } if title == "Zelda"));
        // Um cartão do Game Boy abre a aba Extras, não a do SNES.
        m.select_console(Console::Snes);
        assert_eq!(m.lib.consoles[m.console].0, Tab::Console(Console::Snes));
        m.select_console(Console::Gb);
        assert_eq!(m.lib.consoles[m.console].0, Tab::Extras);
    }

    #[test]
    fn boot_goes_to_consoles_then_list() {
        let mut m = Menu::new(lib(&[Console::Snes, Console::Psx], 3), Path::new("/nada"), 0.0);
        assert_eq!(m.screen, Screen::Boot);
        m.update(NONE, NONE, BOOT_S - 0.1);
        assert_eq!(m.screen, Screen::Boot);
        m.update(NONE, NONE, BOOT_S + 0.01);
        assert_eq!(m.screen, Screen::Consoles);
        tap(&mut m, Joypad::RIGHT, 5.0);
        assert_eq!(m.lib.consoles[m.console].0, Tab::Console(Console::Psx));
        tap(&mut m, Joypad::RIGHT, 5.1); // dá a volta
        assert_eq!(m.lib.consoles[m.console].0, Tab::Console(Console::Snes));
        tap(&mut m, Joypad::A, 5.2);
        assert_eq!(m.screen, Screen::Games);
        tap(&mut m, Joypad::B, 5.3);
        assert_eq!(m.screen, Screen::Consoles);
    }

    #[test]
    fn one_console_skips_the_console_screen() {
        let mut m = Menu::new(lib(&[Console::Snes], 3), Path::new("/nada"), 0.0);
        m.update(NONE, NONE, BOOT_S + 0.01);
        assert_eq!(m.screen, Screen::Games);
        // Mesmo com um console só, B volta para a escolha do console.
        tap(&mut m, Joypad::B, 3.0);
        assert_eq!(m.screen, Screen::Consoles);
    }

    #[test]
    fn list_moves_pages_and_repeats() {
        let mut m = Menu::new(lib(&[Console::Snes], 60), Path::new("/nada"), 0.0);
        m.go(Screen::Games, 0.0);
        tap(&mut m, Joypad::DOWN, 1.0);
        tap(&mut m, Joypad::DOWN, 1.1);
        assert_eq!(sel(&m), 2);
        tap(&mut m, Joypad::UP, 1.2);
        assert_eq!(sel(&m), 1);
        tap(&mut m, Joypad::UP, 1.3);
        tap(&mut m, Joypad::UP, 1.4); // não passa do topo
        assert_eq!(sel(&m), 0);
        tap(&mut m, Joypad::RIGHT, 1.5);
        assert_eq!(sel(&m), LIST_ROWS);
        tap(&mut m, Joypad::LEFT, 1.6);
        assert_eq!(sel(&m), 0);

        // Segurar baixo: um passo na hora, depois repete após o atraso.
        let mut t = 2.0;
        m.update(Joypad(Joypad::DOWN), Joypad(Joypad::DOWN), t);
        assert_eq!(sel(&m), 1);
        while t < 2.0 + REPEAT_DELAY_S + 0.5 {
            t += 1.0 / 60.0;
            m.update(NONE, Joypad(Joypad::DOWN), t);
        }
        assert!(sel(&m) > 4, "segurar deveria repetir, sel = {}", sel(&m));
        m.update(NONE, NONE, t + 0.1);
        let parado = sel(&m);
        m.update(NONE, NONE, t + 1.0);
        assert_eq!(sel(&m), parado);
        // A seleção nunca sai da janela visível.
        let (s, top) = m.sel[&Tab::Console(Console::Snes)];
        assert!(s >= top && s < top + LIST_ROWS);
    }

    #[test]
    fn l_and_r_jump_by_letter() {
        let mut m = Menu::new(sorted(lib(&[Console::Snes], 16)), Path::new("/nada"), 0.0);
        m.go(Screen::Games, 0.0);
        let first = |m: &Menu| m.lib.consoles[0].1[sel(m)].title.chars().next().unwrap();
        assert_eq!(first(&m), 'A');
        tap(&mut m, Joypad::R, 1.0);
        assert_eq!(first(&m), 'B');
        tap(&mut m, Joypad::R, 1.1);
        assert_eq!(first(&m), 'C');
        tap(&mut m, Joypad::L, 1.2);
        assert_eq!(first(&m), 'B');
        // L volta para o primeiro jogo da letra anterior.
        let i = sel(&m);
        assert_ne!(m.lib.consoles[0].1[i - 1].title.chars().next().unwrap(), 'B');
    }

    #[test]
    fn a_inserts_media_then_launches_and_comes_back() {
        let mut m = Menu::new(lib(&[Console::Snes, Console::Psx], 5), Path::new("/nada"), 0.0);
        m.go(Screen::Consoles, 0.0);
        tap(&mut m, Joypad::RIGHT, 0.1);
        tap(&mut m, Joypad::A, 0.2);
        tap(&mut m, Joypad::DOWN, 0.3);
        tap(&mut m, Joypad::DOWN, 0.4);
        let expected = m.lib.consoles[1].1[2].path.clone();
        assert!(tap(&mut m, Joypad::A, 1.0).is_none());
        assert!(matches!(m.screen, Screen::Insert { console: Console::Psx, .. }));
        // Durante a animação, apertar botão não pula nada.
        assert!(tap(&mut m, Joypad::A, 1.5).is_none());
        assert!(m.update(NONE, NONE, 1.0 + INSERT_S - 0.05).is_none());
        let act = m.update(NONE, NONE, 1.0 + INSERT_S + 0.01);
        match act {
            Some(Action::Launch { console, game }) => {
                assert_eq!(console, Console::Psx);
                assert_eq!(game, expected);
            }
            _ => panic!("o jogo deveria ligar ao fim da animação"),
        }
        // Ao voltar do jogo, a lista está no mesmo jogo.
        assert_eq!(m.screen, Screen::Games);
        assert_eq!(sel(&m), 2);
    }

    #[test]
    fn select_opens_settings_and_b_goes_back() {
        let mut m = Menu::new(lib(&[Console::Snes, Console::Psx], 3), Path::new("/nada"), 0.0);
        m.go(Screen::Games, 0.0);
        tap(&mut m, Joypad::SELECT, 1.0);
        assert!(matches!(m.screen, Screen::Options { .. }));
        tap(&mut m, Joypad::B, 1.1);
        assert_eq!(m.screen, Screen::Games);
        m.go(Screen::Consoles, 2.0);
        tap(&mut m, Joypad::SELECT, 2.1);
        tap(&mut m, Joypad::SELECT, 2.2); // SELECT também fecha
        assert_eq!(m.screen, Screen::Consoles);
    }

    #[test]
    fn options_toggle_and_report() {
        let mut m = Menu::new(lib(&[Console::Snes], 3), Path::new("/nada"), 0.0);
        m.go(Screen::Consoles, 0.0);
        tap(&mut m, Joypad::SELECT, 0.1);
        // Rede: começa ligada (padrão) e desliga.
        match tap(&mut m, Joypad::A, 0.2) {
            Some(Action::Network(false)) => {}
            _ => panic!("A na rede deveria desligar"),
        }
        assert!(!m.cfg.network);
        tap(&mut m, Joypad::DOWN, 0.3); // Wi-Fi
        tap(&mut m, Joypad::DOWN, 0.31); // SSH
        match tap(&mut m, Joypad::A, 0.32) {
            Some(Action::Ssh(false)) => {}
            _ => panic!("A no SSH deveria desligar"),
        }
        tap(&mut m, Joypad::DOWN, 0.33); // senha do SSH
        tap(&mut m, Joypad::DOWN, 0.34);
        match tap(&mut m, Joypad::RIGHT, 0.4) {
            Some(Action::Config(c)) => assert_eq!(c.aspect, AspectMode::FourThreeConsole),
            _ => panic!("direita na tela deveria trocar 4:3 por esticada"),
        }
        tap(&mut m, Joypad::DOWN, 0.41);
        match tap(&mut m, Joypad::A, 0.42) {
            Some(Action::Config(c)) => assert_eq!(c.theme, Theme::NinetiesCd),
            _ => panic!("A no tema deveria trocar para anos 90 CD"),
        }
        tap(&mut m, Joypad::DOWN, 0.445);
        match tap(&mut m, Joypad::A, 0.447) {
            Some(Action::Config(c)) => assert!(!c.curve),
            _ => panic!("A na curva deveria desligar"),
        }
        tap(&mut m, Joypad::DOWN, 0.45);
        match tap(&mut m, Joypad::A, 0.46) {
            Some(Action::Config(c)) => assert!(c.show_stats),
            _ => panic!("A em FPS e temperatura deveria ligar"),
        }
        tap(&mut m, Joypad::DOWN, 0.5);
        match tap(&mut m, Joypad::A, 0.6) {
            Some(Action::Config(c)) => assert!(c.zaparoo_mode),
            _ => panic!("A no modo Zaparoo deveria ligar"),
        }
        // RetroAchievements: A abre a tela do login, B volta.
        tap(&mut m, Joypad::DOWN, 0.62);
        assert!(tap(&mut m, Joypad::A, 0.64).is_none());
        assert!(matches!(m.screen, Screen::RetroAchievements { .. }));
        tap(&mut m, Joypad::B, 0.66);
        assert!(matches!(m.screen, Screen::Options { .. }));
        tap(&mut m, Joypad::DOWN, 0.7);
        assert!(matches!(tap(&mut m, Joypad::A, 0.8), Some(Action::Rescan)));
        // Atualização sem update_url: A não faz nada.
        tap(&mut m, Joypad::DOWN, 0.805);
        assert!(tap(&mut m, Joypad::A, 0.806).is_none());
        assert!(matches!(m.update, UpdState::Off));
        // Sobre e Informações técnicas abrem e B volta para as opções.
        tap(&mut m, Joypad::DOWN, 0.81);
        tap(&mut m, Joypad::A, 0.82);
        assert!(matches!(m.screen, Screen::About { .. }));
        tap(&mut m, Joypad::B, 0.83);
        assert!(matches!(m.screen, Screen::Options { .. }));
        tap(&mut m, Joypad::DOWN, 0.84);
        tap(&mut m, Joypad::A, 0.85);
        assert!(matches!(m.screen, Screen::TechInfo { .. }));
        tap(&mut m, Joypad::B, 0.86);
        assert!(matches!(m.screen, Screen::Options { .. }));
        tap(&mut m, Joypad::DOWN, 0.9);
        // Desligar pede dois A; sair da linha cancela.
        assert!(tap(&mut m, Joypad::A, 1.0).is_none());
        tap(&mut m, Joypad::UP, 1.1);
        tap(&mut m, Joypad::DOWN, 1.2);
        assert!(tap(&mut m, Joypad::A, 1.3).is_none());
        assert!(matches!(tap(&mut m, Joypad::A, 1.4), Some(Action::PowerOff)));
    }

    #[test]
    fn wifi_pick_network_type_password_and_connect() {
        let mut m = Menu::new(lib(&[Console::Snes], 3), Path::new("/nada"), 0.0);
        m.go(Screen::Consoles, 0.0);
        // Abrir as opções já pede a lista (para mostrar a rede atual).
        assert!(matches!(tap(&mut m, Joypad::SELECT, 0.1), Some(Action::WifiScan { fresh: false })));
        m.wifi_scanned(crate::netctl::sample());
        tap(&mut m, Joypad::DOWN, 0.2);
        assert!(matches!(tap(&mut m, Joypad::A, 0.3), Some(Action::WifiScan { fresh: true })));
        assert!(matches!(m.screen, Screen::Wifi { .. }));
        m.wifi_scanned(crate::netctl::sample());
        // A rede atual não reconecta; a segunda pede senha.
        assert!(tap(&mut m, Joypad::A, 0.4).is_none());
        assert!(matches!(m.screen, Screen::Wifi { .. }));
        tap(&mut m, Joypad::DOWN, 0.5);
        tap(&mut m, Joypad::A, 0.6);
        assert!(matches!(&m.screen, Screen::Keyboard { kb: Kb::WifiPsk(s), .. } if s == "Casa 5G"));
        // Curta demais: fica no teclado com aviso.
        tap(&mut m, Joypad::A, 0.7); // "q"
        assert!(tap(&mut m, Joypad::START, 0.8).is_none());
        assert!(m.osk_err.is_some());
        for i in 0..7 {
            tap(&mut m, Joypad::A, 1.0 + i as f32 * 0.1);
        }
        match tap(&mut m, Joypad::START, 2.0) {
            Some(Action::WifiConnect { ssid, psk }) => {
                assert_eq!(ssid, "Casa 5G");
                assert_eq!(psk.as_deref(), Some("qqqqqqqq"));
            }
            _ => panic!("START deveria conectar"),
        }
        assert!(matches!(m.screen, Screen::Wifi { .. }));
        assert_eq!(m.wifi.connecting.as_deref(), Some("Casa 5G"));
        m.wifi_connected(Err("falhou".into()));
        assert!(m.wifi.status.as_deref().unwrap().starts_with("Não conectou"));
        // B volta às opções.
        tap(&mut m, Joypad::B, 2.1);
        assert!(matches!(m.screen, Screen::Options { .. }));
    }

    #[test]
    fn ssh_password_keyboard_and_cancel() {
        let mut m = Menu::new(lib(&[Console::Snes], 3), Path::new("/nada"), 0.0);
        m.go(Screen::Consoles, 0.0);
        tap(&mut m, Joypad::SELECT, 0.1);
        for i in 0..3 {
            tap(&mut m, Joypad::DOWN, 0.2 + i as f32 * 0.01);
        }
        tap(&mut m, Joypad::A, 0.3);
        assert!(matches!(m.screen, Screen::Keyboard { kb: Kb::SshPassword, .. }));
        // B com o campo vazio cancela.
        tap(&mut m, Joypad::B, 0.4);
        assert!(matches!(m.screen, Screen::Options { .. }));
        tap(&mut m, Joypad::A, 0.5);
        for i in 0..6 {
            tap(&mut m, Joypad::A, 0.6 + i as f32 * 0.1);
        }
        tap(&mut m, Joypad::B, 1.3); // apaga um
        assert!(tap(&mut m, Joypad::START, 1.4).is_none());
        tap(&mut m, Joypad::A, 1.5);
        assert!(matches!(tap(&mut m, Joypad::START, 1.6), Some(Action::SshPassword(p)) if p == "qqqqqq"));
        assert!(matches!(m.screen, Screen::Options { .. }));
    }

    #[test]
    fn zaparoo_mode_lives_on_insert_card() {
        let mut m = Menu::new(lib(&[Console::Snes, Console::Psx], 3), Path::new("/nada"), 0.0);
        m.cfg.zaparoo_mode = true;
        m.update(NONE, NONE, BOOT_S + 0.01);
        assert_eq!(m.screen, Screen::InsertCard { back: None });
        // Sem listas: A, B, START e SELECT sozinhos não fazem nada.
        for (i, b) in [Joypad::A, Joypad::B, Joypad::START, Joypad::SELECT].into_iter().enumerate() {
            tap(&mut m, b, 3.0 + i as f32 * 0.1);
            assert_eq!(m.screen, Screen::InsertCard { back: None });
        }
        // START+SELECT por 3 s abre as opções.
        let both = Joypad(Joypad::START | Joypad::SELECT);
        let mut t = 4.0;
        m.update(both, both, t);
        while t < 4.0 + ZAP_OPTIONS_HOLD_S - 0.1 {
            t += 0.1;
            m.update(NONE, both, t);
            assert_eq!(m.screen, Screen::InsertCard { back: None });
        }
        m.update(NONE, both, 4.0 + ZAP_OPTIONS_HOLD_S + 0.01);
        assert!(matches!(m.screen, Screen::Options { .. }));
        // B volta para "insira".
        tap(&mut m, Joypad::B, 20.0);
        assert_eq!(m.screen, Screen::InsertCard { back: None });

        // Cartão: lendo → mídia entrando → jogo → de volta a "insira".
        m.card_reading(21.0);
        let game = m.lib.consoles[1].1[0].path.clone();
        m.card_boot(Console::Psx, game.clone(), 21.2);
        assert!(matches!(&m.screen, Screen::Insert { console: Console::Psx, .. }));
        match m.update(NONE, NONE, 21.2 + INSERT_S + 0.01) {
            Some(Action::Launch { console, game: g }) => {
                assert_eq!(console, Console::Psx);
                assert_eq!(g, game);
            }
            _ => panic!("o jogo deveria ligar"),
        }
        assert_eq!(m.screen, Screen::InsertCard { back: None });
    }

    #[test]
    fn card_outside_zaparoo_mode_and_unknown_card() {
        let mut m = Menu::new(lib(&[Console::Snes, Console::Psx], 3), Path::new("/nada"), 0.0);
        m.go(Screen::Games, 0.0);
        m.card_reading(1.0);
        assert!(matches!(&m.screen, Screen::InsertCard { back: Some(b) } if **b == Screen::Games));
        m.card_unknown(4.0);
        assert!(m.card_msg.is_some());
        m.update(NONE, NONE, 4.0 + CARD_MSG_S + 0.1);
        assert!(m.card_msg.is_none());
        // B volta para a lista.
        tap(&mut m, Joypad::B, 9.0);
        assert_eq!(m.screen, Screen::Games);
        // Ligar o modo Zaparoo nas opções: ao fechar, "insira".
        tap(&mut m, Joypad::SELECT, 10.0);
        m.cfg.zaparoo_mode = true;
        tap(&mut m, Joypad::B, 10.1);
        assert_eq!(m.screen, Screen::InsertCard { back: None });
        // E desligar volta para as listas.
        m.open_options(11.0);
        m.cfg.zaparoo_mode = false;
        tap(&mut m, Joypad::B, 11.1);
        assert_eq!(m.screen, Screen::Consoles);
    }

    #[test]
    fn update_row_checks_then_installs() {
        let mut m = Menu::new(lib(&[Console::Snes], 3), Path::new("/nada"), 0.0);
        m.cfg.update_url = Some("http://x/manifest.json".into());
        m.go(Screen::Consoles, 0.0);
        tap(&mut m, Joypad::SELECT, 0.1);
        let row = Opt::ALL.iter().position(|o| *o == Opt::Update).unwrap();
        m.opt = row;
        assert!(matches!(tap(&mut m, Joypad::A, 0.2), Some(Action::UpdateCheck)));
        assert!(matches!(m.update, UpdState::Checking));
        let sha = "a".repeat(64);
        let json = format!(r#"{{"version":"9.9.9","url":"p.tar.gz","sha256":"{sha}"}}"#);
        m.update = UpdState::Available(retroplay_domain::update::Manifest::parse(&json, "http://x/manifest.json").unwrap());
        match tap(&mut m, Joypad::A, 0.3) {
            Some(Action::UpdateInstall(mf)) => assert_eq!(mf.url, "http://x/p.tar.gz"),
            _ => panic!("A com versão nova deveria instalar"),
        }
        assert!(matches!(m.update, UpdState::Installing(_)));
    }

    #[test]
    fn options_open_even_without_games() {
        // Sem jogo nenhum, é por aqui que se liga a rede para copiar ROMs.
        let mut m = Menu::new(Library::default(), Path::new("/nada"), 0.0);
        m.update(NONE, NONE, BOOT_S + 0.01);
        tap(&mut m, Joypad::SELECT, 3.0);
        assert!(matches!(m.screen, Screen::Options { .. }));
    }

    #[test]
    fn empty_library_stays_put() {
        let mut m = Menu::new(Library::default(), Path::new("/nada"), 0.0);
        m.update(NONE, NONE, BOOT_S + 0.01);
        assert!(tap(&mut m, Joypad::A, 3.0).is_none());
    }
}
