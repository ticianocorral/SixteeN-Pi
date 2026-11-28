//! As telas do sistema: boot, escolha do console, lista de jogos e a mídia
//! entrando. Tudo em 1280×720, paleta do SNES americano, Varela Round.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use retroplay_domain::media::{Media, MediaArt, CARTRIDGE_BOX, DISC_BOX};
use retroplay_domain::osk::{Osk, OskKey};
use retroplay_domain::wifi::{psk_ok, Network};
use retroplay_domain::{media_art, AspectMode, Config, Console, InfoTable, Joypad, Library};

use crate::paint::{pal, Align, Painter, H, W};
use sdl3::pixels::Color;

/// Quanto dura cada animação, em segundos.
const BOOT_S: f32 = 2.4;
const INSERT_S: f32 = 2.0;
/// A linha da TV abrindo, no começo do boot.
const POWER_ON_S: f32 = 0.35;

/// Repetição ao segurar cima/baixo na lista.
const REPEAT_DELAY_S: f32 = 0.35;
const REPEAT_EVERY_S: f32 = 0.06;

/// Lista de jogos: altura da linha, topo e quantas cabem.
const ROW_H: f32 = 28.0;
const LIST_TOP: f32 = 84.0;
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
    /// Opções (START no console ou na lista). `back` é para onde B volta.
    Options { back: Box<Screen> },
    /// Redes Wi-Fi (Opções → Wi-Fi).
    Wifi { back: Box<Screen> },
    /// Teclado na tela para uma senha.
    Keyboard { kb: Kb, back: Box<Screen> },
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
    Curve,
    Stats,
    Zaparoo,
    Rescan,
    PowerOff,
}

impl Opt {
    pub const ALL: [Opt; 10] = [
        Opt::Network,
        Opt::Wifi,
        Opt::Ssh,
        Opt::SshPassword,
        Opt::Aspect,
        Opt::Curve,
        Opt::Stats,
        Opt::Zaparoo,
        Opt::Rescan,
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
}

pub struct Menu {
    pub lib: Library,
    media_root: PathBuf,
    infos: HashMap<Console, InfoTable>,
    pub screen: Screen,
    /// Instante (s) em que a tela atual começou.
    since: f32,
    console: usize,
    /// Seleção e rolagem da lista, por console.
    sel: HashMap<Console, (usize, usize)>,
    held_since: Option<f32>,
    last_repeat: f32,
    pub cfg: Config,
    opt: usize,
    /// "Desligar" pede um segundo A para confirmar.
    confirm_off: bool,
    /// Endereço na rede, para mostrar nas opções.
    pub address: Option<String>,
    pub wifi: WifiView,
    wifi_sel: usize,
    osk: Osk,
    osk_err: Option<&'static str>,
    /// Recado na linha de baixo das opções ("senha do SSH trocada").
    pub note: Option<String>,
}

fn tag_color(c: Console) -> (Color, Color) {
    match c {
        Console::Nes => (Color::RGB(0x9b, 0x9b, 0x9b), Color::RGB(0x5a, 0x5a, 0x5a)),
        Console::Snes => (pal::LAV, pal::PURPLE),
        Console::Psx => (Color::RGB(0x4a, 0x4a, 0x52), Color::RGB(0x18, 0x18, 0x1c)),
        Console::Genesis => (Color::RGB(0x2c, 0x2c, 0x2c), Color::RGB(0, 0, 0)),
    }
}

fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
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
    }
}

impl Menu {
    pub fn new(lib: Library, media_root: &Path, now: f32) -> Self {
        let infos = lib
            .consoles
            .iter()
            .map(|(c, _)| (*c, InfoTable::load(&media_root.join(c.dir_name()).join("infos"))))
            .collect();
        Menu {
            lib,
            media_root: media_root.to_path_buf(),
            infos,
            screen: Screen::Boot,
            since: now,
            console: 0,
            sel: HashMap::new(),
            held_since: None,
            last_repeat: 0.0,
            cfg: Config::default(),
            opt: 0,
            confirm_off: false,
            address: None,
            wifi: WifiView::default(),
            wifi_sel: 0,
            osk: Osk::default(),
            osk_err: None,
            note: None,
        }
    }

    pub fn select_console(&mut self, c: Console) {
        if let Some(i) = self.lib.consoles.iter().position(|(x, _)| *x == c) {
            self.console = i;
        }
    }

    /// Troca a biblioteca (reindexar) sem perder o console atual.
    pub fn set_library(&mut self, lib: Library) {
        let cur = self.lib.consoles.get(self.console).map(|(c, _)| *c);
        self.lib = lib;
        self.console = cur.and_then(|c| self.lib.consoles.iter().position(|(x, _)| *x == c)).unwrap_or(0);
        self.sel.clear();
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

    fn open_keyboard(&mut self, kb: Kb, now: f32) {
        self.osk = Osk::default();
        self.osk_err = None;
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

    pub fn go(&mut self, s: Screen, now: f32) {
        self.screen = s;
        self.since = now;
    }

    fn current(&self) -> Option<(Console, &[retroplay_domain::Game])> {
        self.lib.consoles.get(self.console).map(|(c, g)| (*c, g.as_slice()))
    }

    /// Atualiza com os botões apertados agora (`pressed`) e segurados.
    pub fn update(&mut self, pressed: Joypad, held: Joypad, now: f32) -> Option<Action> {
        let t = now - self.since;
        match self.screen.clone() {
            Screen::Boot => {
                if t >= BOOT_S {
                    let next = if self.lib.consoles.len() == 1 { Screen::Games } else { Screen::Consoles };
                    self.go(next, now);
                }
            }
            Screen::Consoles => {
                if pressed.held(Joypad::START) {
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
                if pressed.held(Joypad::START) {
                    return self.open_options(now);
                }
                // Campos separados: a lista fica emprestada enquanto o resto muda.
                let (console, games) = self.lib.consoles.get(self.console).map(|(c, g)| (*c, g.as_slice()))?;
                let len = games.len();
                let (mut sel, mut top) = self.sel.get(&console).copied().unwrap_or((0, 0));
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
                self.sel.insert(console, (sel, top));

                if pressed.held(Joypad::A) {
                    if let Some(g) = games.get(sel) {
                        let s = Screen::Insert { console, game: g.path.clone(), title: g.title.clone() };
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
                if pressed.held(Joypad::B) || pressed.held(Joypad::START) {
                    self.go(*back, now);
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
                    Opt::Rescan if pressed.held(Joypad::A) => return Some(Action::Rescan),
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
                if pressed.held(Joypad::B) || pressed.held(Joypad::START) {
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
            Screen::FirstBoot => {}
            Screen::Insert { console, game, .. } => {
                if t >= INSERT_S {
                    self.go(Screen::Games, now);
                    return Some(Action::Launch { console, game });
                }
            }
        }
        None
    }

    pub fn draw(&self, p: &mut Painter, now: f32, pads: usize) {
        let t = now - self.since;
        p.grad(0.0, 0.0, W, H, pal::BG_TOP, pal::BG_BOTTOM);
        match &self.screen {
            Screen::Boot => self.draw_boot(p, t),
            Screen::Consoles => self.draw_consoles(p, pads),
            Screen::Games => self.draw_games(p),
            Screen::Insert { console, game, title } => self.draw_insert(p, t, *console, game, title),
            Screen::Options { .. } => self.draw_options(p),
            Screen::Wifi { .. } => self.draw_wifi(p),
            Screen::Keyboard { kb, .. } => self.draw_keyboard(p, kb, t),
            Screen::FirstBoot => Self::draw_first_boot(p),
        }
    }

    /// O logo B: os quatro botões do SNES americano e "retroplay".
    fn logo(p: &mut Painter, cx: f32, cy: f32, scale: f32) {
        let (r, d) = (22.0 * scale, 44.0 * scale);
        let bx = cx - 205.0 * scale;
        p.circle(bx, cy - d, r, pal::LAV);
        p.circle(bx - d, cy, r, pal::LAV);
        p.circle(bx + d, cy, r, pal::PURPLE);
        p.circle(bx, cy + d, r, pal::PURPLE);
        let x = bx + d + r + 34.0 * scale;
        p.text("retroplay", 92.0 * scale, x, cy - 66.0 * scale, pal::LIGHT, Align::Left);
        p.text("O  S", 26.0 * scale, x + 4.0, cy + 34.0 * scale, pal::LAV, Align::Left);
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
        Self::logo(p, W / 2.0, 320.0, 1.0);
        let (bw, by) = (340.0, 470.0);
        let bx = (W - bw) / 2.0;
        p.frame(bx, by, bw, 10.0, 1.0, pal::DARK, pal::INK);
        let k = ((t - POWER_ON_S) / (BOOT_S - 0.5)).clamp(0.0, 1.0);
        p.fill(bx + 2.0, by + 2.0, (bw - 4.0) * k, 6.0, pal::LAV);
        p.text(concat!("v", env!("CARGO_PKG_VERSION")), 18.0, W / 2.0, 660.0, pal::DARK, Align::Center);
    }

    fn hint(p: &mut Painter, items: &[(&str, &str, Color)], x: f32, y: f32) {
        let mut x = x;
        for (btn, what, col) in items {
            p.circle(x + 13.0, y + 13.0, 13.0, *col);
            let ink = if *col == pal::LAV { pal::INK } else { pal::WHITE };
            if *btn == "≡" {
                // START: três tracinhos (a fonte não tem o símbolo).
                for k in 0..3 {
                    p.fill(x + 7.0, y + 8.0 + k as f32 * 4.5, 12.0, 2.0, ink);
                }
            } else {
                p.text(btn, 16.0, x + 13.0, y + 3.0, ink, Align::Center);
            }
            x += 34.0;
            x += p.text(what, 20.0, x, y, pal::GREY, Align::Left) + 36.0;
        }
    }

    fn draw_consoles(&self, p: &mut Painter, pads: usize) {
        p.text("Escolha o console", 30.0, 56.0, 40.0, pal::LIGHT, Align::Left);
        let pads_txt = match pads {
            0 => "sem controle".to_string(),
            1 => "1 controle".to_string(),
            n => format!("{n} controles"),
        };
        p.text(&pads_txt, 20.0, W - 56.0, 46.0, pal::GREY, Align::Right);

        let n = self.lib.consoles.len().max(1) as f32;
        let col_w = 270.0;
        let x0 = (W - col_w * n) / 2.0;
        for (i, (console, games)) in self.lib.consoles.iter().enumerate() {
            let x = x0 + col_w * i as f32;
            let selected = i == self.console;
            if selected {
                p.frame(x + 8.0, 170.0, col_w - 16.0, 370.0, 3.0, pal::LAV, pal::INK);
            }
            // A foto do console (media/consoles/<console>.png); sem foto, o
            // bloco na cor do console.
            let img = self.media_root.join("consoles").join(format!("{}.png", console.dir_name()));
            let (bw, bh) = if selected { (230.0, 190.0) } else { (200.0, 165.0) };
            let shown = p.image(&img, x + (col_w - bw) / 2.0, 200.0 + (190.0 - bh) / 2.0, bw, bh, 0.0);
            if shown.is_none() {
                let (top, bottom) = tag_color(*console);
                p.grad(x + 45.0, 215.0, col_w - 90.0, 150.0, top, bottom);
            }
            let name_c = if selected { pal::WHITE } else { pal::GREY };
            p.text(label(*console), 26.0, x + col_w / 2.0, 420.0, name_c, Align::Center);
            let count = if games.len() == 1 { "1 jogo".to_string() } else { format!("{} jogos", games.len()) };
            p.text(&count, 18.0, x + col_w / 2.0, 460.0, pal::DARK, Align::Center);
        }
        Self::hint(p, &[("A", "entrar", pal::PURPLE), ("≡", "opções", pal::LAV)], W / 2.0 - 150.0, 640.0);
    }

    fn draw_options(&self, p: &mut Painter) {
        p.text("Opções", 30.0, 56.0, 40.0, pal::LIGHT, Align::Left);
        self.header_address(p);

        let (x, w, row_h) = (260.0, 760.0, 45.0);
        let y0 = 104.0;
        let on_off = |b: bool, on: &str, off: &str| Some((if b { on } else { off }.to_string(), b));
        for (i, opt) in Opt::ALL.iter().enumerate() {
            let y = y0 + i as f32 * row_h;
            let selected = i == self.opt;
            if selected {
                p.fill(x, y, w, row_h - 6.0, pal::PURPLE);
                p.fill(x, y, 4.0, row_h - 6.0, pal::LAV);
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
                            AspectMode::Stretched => "esticada",
                        }
                        .to_string(),
                        true,
                    )),
                ),
                Opt::Curve => ("Curva da tela (TV de tubo)", on_off(self.cfg.curve, "ligada", "desligada")),
                Opt::Stats => ("Mostrar FPS e temperatura", on_off(self.cfg.show_stats, "ligado", "desligado")),
                Opt::Zaparoo => ("Modo Zaparoo (só cartucho)", on_off(self.cfg.zaparoo_mode, "ligado", "desligado")),
                Opt::Rescan => ("Reindexar jogos", None),
                Opt::PowerOff => (if self.confirm_off && selected { "Aperte A de novo para desligar" } else { "Desligar" }, None),
            };
            let c = if selected { pal::WHITE } else { pal::LIGHT };
            p.text(name, 24.0, x + 22.0, y + 5.0, c, Align::Left);
            if let Some((v, on)) = value {
                let vw = p.assets.measure(&v, 20.0) + 24.0;
                let (bg, fg) = if on { (pal::LAV, pal::INK) } else { (pal::DARK, pal::LIGHT) };
                p.fill(x + w - 18.0 - vw, y + 4.0, vw, 30.0, bg);
                p.text(&v, 20.0, x + w - 18.0 - vw / 2.0, y + 6.0, fg, Align::Center);
            }
        }
        let note = match Opt::ALL[self.opt] {
            Opt::Network => "Desligada: Wi-Fi, pasta de jogos e SSH param.",
            Opt::Wifi => "Escolha a rede e digite a senha com o controle.",
            Opt::Ssh => "ssh retroplay@retroplay.local · desligado, a pasta de jogos continua.",
            Opt::SshPassword => "Usuário retroplay. Pelo menos 6 caracteres.",
            Opt::Aspect => "Vale para todos os consoles.",
            Opt::Curve => "Desligada, a imagem fica reta (o sinal da época continua).",
            Opt::Stats => "No jogo, pequeno no canto de cima (na barra preta em 4:3).",
            Opt::Zaparoo => "Sem listas: o jogo liga e desliga pelo cartão NFC.",
            Opt::Rescan => "Lê a pasta de jogos de novo.",
            Opt::PowerOff => "Desliga o RetroPlay_OS com segurança.",
        };
        let note = self.note.as_deref().unwrap_or(note);
        p.text(note, 20.0, W / 2.0, y0 + Opt::ALL.len() as f32 * row_h + 20.0, pal::GREY, Align::Center);
        Self::hint(p, &[("A", "mudar", pal::PURPLE), ("B", "voltar", pal::LAV)], W / 2.0 - 140.0, 640.0);
    }

    fn draw_first_boot(p: &mut Painter) {
        Self::logo(p, W / 2.0, 150.0, 0.62);
        p.text("Preparando o RetroPlay_OS", 34.0, W / 2.0, 250.0, pal::WHITE, Align::Center);
        p.text(
            "É a primeira vez ligando. Leva até 2 minutos e o Pi reinicia sozinho.",
            22.0,
            W / 2.0,
            304.0,
            pal::LIGHT,
            Align::Center,
        );
        p.text("Não desligue nem tire o cartão.", 22.0, W / 2.0, 338.0, pal::LAV, Align::Center);

        let (x, y0, step) = (300.0, 410.0, 50.0);
        p.text("Depois que ligar:", 22.0, x, y0 - 2.0, pal::GREY, Align::Left);
        let steps = [
            "START, Wi-Fi: escolha a rede e digite a senha com o controle.",
            "Copie as ROMs para smb://retroplay.local/retroplay, em roms/<console>.",
            "START, Reindexar jogos.",
            "SSH: retroplay@retroplay.local · senha superpi (troque em START).",
        ];
        for (i, s) in steps.iter().enumerate() {
            let y = y0 + 40.0 + i as f32 * step;
            p.circle(x + 13.0, y + 13.0, 13.0, pal::PURPLE);
            p.text(&(i + 1).to_string(), 16.0, x + 13.0, y + 3.0, pal::WHITE, Align::Center);
            p.text(s, 20.0, x + 40.0, y + 1.0, pal::LIGHT, Align::Left);
        }
    }

    fn header_address(&self, p: &mut Painter) {
        let addr = match (&self.address, self.cfg.network) {
            (_, false) => "rede desligada".to_string(),
            (Some(ip), true) => format!("retroplay.local · {ip}"),
            (None, true) => "retroplay.local · sem conexão".to_string(),
        };
        p.text(&addr, 20.0, W - 56.0, 46.0, pal::GREY, Align::Right);
    }

    fn draw_wifi(&self, p: &mut Painter) {
        p.text("Wi-Fi", 30.0, 56.0, 40.0, pal::LIGHT, Align::Left);
        self.header_address(p);
        let (x, w, row_h, rows) = (260.0, 760.0, 52.0, 8usize);
        let y0 = 120.0;
        if !self.cfg.network {
            p.text("A rede está desligada. Ligue na linha Rede das opções.", 24.0, W / 2.0, 320.0, pal::LIGHT, Align::Center);
        } else if self.wifi.networks.is_empty() {
            let msg = if self.wifi.scanning { "Procurando redes…" } else { "Nenhuma rede encontrada." };
            p.text(msg, 24.0, W / 2.0, 320.0, pal::LIGHT, Align::Center);
        }
        let top = self.wifi_sel.saturating_sub(rows - 1);
        for (i, net) in self.wifi.networks.iter().enumerate().skip(top).take(rows) {
            let y = y0 + (i - top) as f32 * row_h;
            let selected = i == self.wifi_sel;
            let bg = if selected { pal::PURPLE } else { pal::INK };
            if selected {
                p.fill(x, y, w, row_h - 6.0, pal::PURPLE);
                p.fill(x, y, 4.0, row_h - 6.0, pal::LAV);
            }
            let c = if selected { pal::WHITE } else { pal::LIGHT };
            p.text(&short(&net.ssid, 34), 24.0, x + 22.0, y + 8.0, c, Align::Left);
            // Sinal: quatro tracinhos subindo.
            let bx = x + w - 52.0;
            for k in 0..4u8 {
                let h = 8.0 + k as f32 * 6.0;
                let col = if k < net.bars() { pal::LAV } else { pal::DARK };
                p.fill(bx + k as f32 * 9.0, y + 34.0 - h, 6.0, h, col);
            }
            // Cadeado: rede com senha.
            if net.secure {
                let lx = bx - 34.0;
                p.frame(lx + 3.0, y + 10.0, 12.0, 12.0, 2.5, pal::GREY, bg);
                p.fill(lx, y + 18.0, 18.0, 14.0, pal::GREY);
            }
            if net.active {
                let tw = p.assets.measure("conectado", 18.0) + 20.0;
                let tx = bx - 52.0 - tw;
                p.fill(tx, y + 8.0, tw, 28.0, pal::LAV);
                p.text("conectado", 18.0, tx + tw / 2.0, y + 10.0, pal::INK, Align::Center);
            }
        }
        let status = match (&self.wifi.connecting, &self.wifi.status) {
            (Some(ssid), _) => Some(format!("Conectando em {ssid}…")),
            (None, Some(s)) => Some(s.clone()),
            (None, None) if self.wifi.scanning && !self.wifi.networks.is_empty() => Some("Procurando redes…".into()),
            _ => None,
        };
        if let Some(s) = status {
            p.text(&s, 22.0, W / 2.0, y0 + rows as f32 * row_h + 20.0, pal::LIGHT, Align::Center);
        }
        Self::hint(
            p,
            &[("A", "conectar", pal::PURPLE), ("X", "procurar", pal::LAV), ("B", "voltar", pal::LAV)],
            W / 2.0 - 230.0,
            640.0,
        );
    }

    fn draw_keyboard(&self, p: &mut Painter, kb: &Kb, t: f32) {
        let (title, sub) = match kb {
            Kb::WifiPsk(ssid) => ("Senha do Wi-Fi", short(ssid, 30)),
            Kb::SshPassword => ("Nova senha do SSH", "usuário retroplay".to_string()),
        };
        p.text(title, 30.0, 56.0, 40.0, pal::LIGHT, Align::Left);
        p.text(&sub, 20.0, W - 56.0, 46.0, pal::GREY, Align::Right);

        // O campo, com o cursor piscando no fim.
        let (fx, fy, fw, fh) = (260.0, 112.0, 760.0, 64.0);
        p.frame(fx, fy, fw, fh, 2.0, pal::LAV, pal::SLOT);
        let shown = self.osk.display();
        let tw = if shown.is_empty() {
            p.text("digite com o controle", 26.0, fx + 36.0, fy + 15.0, pal::DARK, Align::Left);
            0.0
        } else {
            p.text(&shown, 30.0, fx + 22.0, fy + 13.0, pal::WHITE, Align::Left)
        };
        if (t * 2.0) as i32 % 2 == 0 {
            p.fill(fx + 24.0 + tw, fy + 14.0, 3.0, 36.0, pal::LAV);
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
                    if sel { (pal::LAV, pal::LAV, pal::INK) } else { (pal::DARK, pal::INK, pal::LIGHT) };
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
            &[("A", "digitar", pal::PURPLE), ("B", "apagar", pal::LAV), ("X", "aA#", pal::LAV), ("≡", "pronto", pal::LAV)],
            W / 2.0 - 280.0,
            640.0,
        );
    }

    fn draw_games(&self, p: &mut Painter) {
        let Some((console, games)) = self.current() else {
            p.text("Nenhum jogo. Copie ROMs para a pasta de jogos.", 26.0, W / 2.0, 340.0, pal::LIGHT, Align::Center);
            return;
        };
        let (sel, top) = self.sel.get(&console).copied().unwrap_or((0, 0));
        let header = format!("{} · {}", label(console), games.len());
        p.text(&header, 20.0, 48.0, 40.0, pal::LAV, Align::Left);

        for (row, g) in games.iter().enumerate().skip(top).take(LIST_ROWS) {
            let y = LIST_TOP + (row - top) as f32 * ROW_H;
            let selected = row == sel;
            if selected {
                p.fill(36.0, y, LIST_W - 36.0, ROW_H, pal::PURPLE);
                p.fill(36.0, y, 4.0, ROW_H, pal::LAV);
            }
            let c = if selected {
                pal::WHITE
            } else if row % 2 == 0 {
                pal::LIGHT
            } else {
                pal::GREY
            };
            // Nome longo: corta com reticências para caber na coluna.
            let max_w = LIST_W - 36.0 - 28.0;
            let mut name = g.title.clone();
            if p.assets.measure(&name, 20.0) > max_w {
                while !name.is_empty() && p.assets.measure(&format!("{name}…"), 20.0) > max_w {
                    name.pop();
                }
                name = format!("{}…", name.trim_end());
            }
            p.text(&name, 20.0, 50.0, y + 3.0, c, Align::Left);
        }

        // Capa à direita, 1:1, nunca ampliada.
        let cx = LIST_W + (W - LIST_W - COVER.0) / 2.0;
        let cy = 96.0;
        if let Some(g) = games.get(sel) {
            let stem = g.path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            let cover = self.media_root.join(console.dir_name()).join("cover").join(format!("{stem}.png"));
            if p.image(&cover, cx, cy, COVER.0, COVER.1, 0.0).is_none() {
                p.frame(cx, cy, COVER.0, COVER.1, 2.0, pal::DARK, pal::INK);
                p.text(&g.title, 28.0, cx + COVER.0 / 2.0, cy + COVER.1 / 2.0 - 18.0, pal::GREY, Align::Center);
            }
            // Embaixo da capa, só o ano.
            if let Some(year) = self.infos.get(&console).and_then(|t| t.year(&g.path)) {
                p.text(year, 24.0, cx + COVER.0 / 2.0, cy + COVER.1 + 24.0, pal::LIGHT, Align::Center);
            }
        }
        Self::hint(
            p,
            &[("A", "jogar", pal::PURPLE), ("B", "voltar", pal::LAV), ("≡", "opções", pal::LAV)],
            LIST_W + 40.0,
            652.0,
        );
    }

    fn draw_insert(&self, p: &mut Painter, t: f32, console: Console, game: &Path, title: &str) {
        let art = media_art(&self.media_root, console, game);
        let (cw, ch) = (CARTRIDGE_BOX.0 as f32, CARTRIDGE_BOX.1 as f32);
        // SNES entra 50% no slot; NES e Genesis, 40%.
        let depth = if console == Console::Snes { 0.5 } else { 0.4 };
        let (gw, gh) = match console {
            Console::Nes => (cw * 0.62, cw * 0.69),
            Console::Genesis => (cw * 0.78, cw * 0.62),
            _ => (cw, ch),
        };
        let h = match &art {
            MediaArt::Photo(_) => ch,
            MediaArt::Generic { .. } => gh,
        };
        // O conjunto fica no meio da tela: a parte do cartucho que sobra fora
        // do slot no fim, o slot (20) e os dois textos embaixo (~116).
        let (slot_y, text_y) = match console.media() {
            Media::Cartridge => {
                let visible = h * (1.0 - depth);
                let slot = (H - (visible + 116.0)) / 2.0 + visible;
                (slot, slot + 46.0)
            }
            Media::Disc => (470.0, 520.0),
        };
        match console.media() {
            Media::Cartridge => {
                let k = ease((t - 0.25) / 1.1);
                let y = slot_y - h + k * depth * h;
                p.clip(Some((0.0, 0.0, W, slot_y + 2.0)));
                match &art {
                    MediaArt::Photo(path) => {
                        if p.image(path, (W - cw) / 2.0, y, cw, ch, 0.0).is_none() {
                            self.generic_cart(p, console, None, title, (W - gw) / 2.0, y, gw, gh);
                        }
                    }
                    MediaArt::Generic { label } => {
                        self.generic_cart(p, console, label.as_deref(), title, (W - gw) / 2.0, y, gw, gh);
                    }
                }
                p.clip(None);
                // O mesmo slot da tela "Insira um cartucho": fino.
                let sw = W * 0.4;
                p.frame((W - sw) / 2.0, slot_y, sw, 20.0, 3.0, pal::GREY, pal::SLOT);
            }
            Media::Disc => {
                let dw = DISC_BOX.0 as f32;
                let cy = 290.0;
                p.circle(W / 2.0, cy, dw / 2.0 + 26.0, Color::RGB(0x8e, 0x8c, 0x96));
                p.circle(W / 2.0, cy, dw / 2.0 + 18.0, Color::RGB(0x2a, 0x29, 0x30));
                let k = ease(t / 0.9);
                let scale = 1.18 - 0.18 * k;
                let y = cy - (1.0 - k) * 260.0;
                let spin = (t * 540.0) as f64;
                let s = dw * scale;
                let shown = match &art {
                    MediaArt::Photo(path) => p.image_scaled(path, DISC_BOX, W / 2.0, y, scale, spin),
                    MediaArt::Generic { .. } => false,
                };
                if !shown {
                    p.circle(W / 2.0, y, s / 2.0, Color::RGB(0xd0, 0xd2, 0xdc));
                    p.circle(W / 2.0, y, s / 2.0 - 6.0, Color::RGB(0x30, 0x2e, 0x3a));
                    p.text(title, 22.0, W / 2.0, y - 60.0, pal::LIGHT, Align::Center);
                    p.circle(W / 2.0, y, s * 0.09, Color::RGB(0x0c, 0x0b, 0x10));
                }
            }
        }
        p.text(title, 30.0, W / 2.0, text_y, pal::LIGHT, Align::Center);
        p.text(label(console), 18.0, W / 2.0, text_y + 46.0, pal::GREY, Align::Center);
    }

    /// Cartucho genérico no formato do console, com a capa como etiqueta.
    #[allow(clippy::too_many_arguments)]
    fn generic_cart(&self, p: &mut Painter, console: Console, label: Option<&Path>, title: &str, x: f32, y: f32, w: f32, h: f32) {
        let shell = match console {
            Console::Genesis => Color::RGB(0x1c, 0x1c, 0x1f),
            Console::Nes => Color::RGB(0xa9, 0xa7, 0xa4),
            _ => pal::GREY,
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
            p.fill(lx, ly, lw, lh, pal::PURPLE);
            p.text(title, 20.0, lx + lw / 2.0, ly + lh / 2.0 - 12.0, pal::WHITE, Align::Center);
        }
    }
}

#[cfg(test)]
mod tests {
    //! O caminho do menu sem tela nem controle: boot → console → lista →
    //! mídia entrando → jogo, com os botões chegando como no loop real.
    use super::*;
    use retroplay_domain::Game;

    fn game(console: &str, title: &str) -> Game {
        Game { path: PathBuf::from(format!("/j/{console}/{title} (USA).zip")), title: title.to_string() }
    }

    fn lib(consoles: &[Console], n: usize) -> Library {
        let names = ["Aladdin", "Alien 3", "Batman", "Biker Mice", "Contra", "Donkey Kong", "F-Zero", "Final Fight"];
        Library {
            consoles: consoles
                .iter()
                .map(|c| {
                    let games = (0..n).map(|i| game(c.dir_name(), &format!("{} {i:02}", names[i % names.len()]))).collect();
                    (*c, games)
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
    fn boot_goes_to_consoles_then_list() {
        let mut m = Menu::new(lib(&[Console::Snes, Console::Psx], 3), Path::new("/nada"), 0.0);
        assert_eq!(m.screen, Screen::Boot);
        m.update(NONE, NONE, BOOT_S - 0.1);
        assert_eq!(m.screen, Screen::Boot);
        m.update(NONE, NONE, BOOT_S + 0.01);
        assert_eq!(m.screen, Screen::Consoles);
        tap(&mut m, Joypad::RIGHT, 5.0);
        assert_eq!(m.lib.consoles[m.console].0, Console::Psx);
        tap(&mut m, Joypad::RIGHT, 5.1); // dá a volta
        assert_eq!(m.lib.consoles[m.console].0, Console::Snes);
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
        let (s, top) = m.sel[&Console::Snes];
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
    fn start_opens_options_and_b_goes_back() {
        let mut m = Menu::new(lib(&[Console::Snes, Console::Psx], 3), Path::new("/nada"), 0.0);
        m.go(Screen::Games, 0.0);
        tap(&mut m, Joypad::START, 1.0);
        assert!(matches!(m.screen, Screen::Options { .. }));
        tap(&mut m, Joypad::B, 1.1);
        assert_eq!(m.screen, Screen::Games);
        m.go(Screen::Consoles, 2.0);
        tap(&mut m, Joypad::START, 2.1);
        tap(&mut m, Joypad::START, 2.2); // START também fecha
        assert_eq!(m.screen, Screen::Consoles);
    }

    #[test]
    fn options_toggle_and_report() {
        let mut m = Menu::new(lib(&[Console::Snes], 3), Path::new("/nada"), 0.0);
        m.go(Screen::Consoles, 0.0);
        tap(&mut m, Joypad::START, 0.1);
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
            Some(Action::Config(c)) => assert_eq!(c.aspect, AspectMode::Stretched),
            _ => panic!("direita na tela deveria trocar 4:3 por esticada"),
        }
        tap(&mut m, Joypad::DOWN, 0.43);
        match tap(&mut m, Joypad::A, 0.44) {
            Some(Action::Config(c)) => assert!(!c.curve),
            _ => panic!("A na curva da tela deveria desligar"),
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
        tap(&mut m, Joypad::DOWN, 0.7);
        assert!(matches!(tap(&mut m, Joypad::A, 0.8), Some(Action::Rescan)));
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
        assert!(matches!(tap(&mut m, Joypad::START, 0.1), Some(Action::WifiScan { fresh: false })));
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
        tap(&mut m, Joypad::START, 0.1);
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
    fn options_open_even_without_games() {
        // Sem jogo nenhum, é por aqui que se liga a rede para copiar ROMs.
        let mut m = Menu::new(Library::default(), Path::new("/nada"), 0.0);
        m.update(NONE, NONE, BOOT_S + 0.01);
        tap(&mut m, Joypad::START, 3.0);
        assert!(matches!(m.screen, Screen::Options { .. }));
    }

    #[test]
    fn empty_library_stays_put() {
        let mut m = Menu::new(Library::default(), Path::new("/nada"), 0.0);
        m.update(NONE, NONE, BOOT_S + 0.01);
        assert!(tap(&mut m, Joypad::A, 3.0).is_none());
    }
}
