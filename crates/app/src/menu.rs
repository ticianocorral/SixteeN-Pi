//! As telas do sistema: boot, escolha do console, lista de jogos e a mídia
//! entrando. Tudo em 1280×720, grafite com os botões do SNES americano, Varela Round.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use retroplay_domain::media::{Media, MediaArt, CARTRIDGE_BOX};
use retroplay_domain::osk::{Osk, OskKey};
use retroplay_domain::wifi::{psk_ok, Network};
use retroplay_domain::cover::COVER_BOX;
use retroplay_domain::history::{duration, history_path, Date, History};
use retroplay_domain::{back_cover_path, cover_path, logo_path, media_art, AspectMode, Config, Console, InfoTable, Joypad, Library, Tab, Theme};

use crate::paint::{icons, pal, Align, Async, Painter, H, W};
use crate::sfx::Sfx;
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
/// Quanto dura o cartucho saindo, ao fechar o jogo (A ou B pulam).
const EJECT_S: f32 = 2.3;
/// O selo "Zerado" sendo carimbado.
const STAMP_S: f32 = 0.22;
/// Até onde o cartucho afunda na boca do slot (a partir do topo dela); abaixo
/// disso fica a borda da frente.
const SLOT_SINK: f32 = 14.0;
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

/// A caixa da capa na lista (1:1 em 720p): todas com a mesma altura.
const COVER: (f32, f32) = (COVER_BOX.0 as f32, COVER_BOX.1 as f32);
/// O quadro de um jogo sem capa: a largura comum das capas de SNES.
const NO_COVER_W: f32 = 532.0;
/// A capa na tela de inserir o cartucho.
const INSERT_COVER: (f32, f32) = (500.0, 400.0);

/// As miniaturas que as telas pedem para cada jogo, nos tamanhos em que
/// pedem: a capa da lista de todos primeiro (é o que rola), depois a capa
/// da tela de inserir, o cartucho, a logo do painel e, por último, a
/// contracapa. Só a arte que existe
/// (de dentro do `.sixt` ou de `assets/`). Usada pela preparação de fundo
/// e pelo `retroplay thumbs`. `scales`: as escalas do painel do jogo
/// (`panel_scale`); fora do painel as telas são sempre de 720p.
pub fn art_jobs(media: &Path, games: &[(Console, PathBuf)], scales: &[f32]) -> Vec<(PathBuf, (u32, u32))> {
    let size = |(w, h): (f32, f32)| (w as u32, h as u32);
    let mut covers = Vec::new();
    let mut rest = Vec::new();
    let mut backs = Vec::new();
    for (console, game) in games {
        let cover = cover_path(media, *console, game);
        if retroplay_domain::sixt::exists(&cover) {
            covers.push((cover.clone(), size(COVER)));
            rest.push((cover, size(INSERT_COVER)));
        }
        if let MediaArt::Photo(cart) = media_art(media, *console, game) {
            rest.push((cart.clone(), size(insert_photo_box(*console))));
            // O do painel só entra com o painel ampliado: em 720p ele é
            // feito na primeira vez que o jogo abre, como sempre foi.
            for k in scales.iter().filter(|k| **k != 1.0) {
                let (w, h) = PanelFit::new(*console, photo_aspect(&cart)).cart;
                rest.push((cart.clone(), size((w * k, h * k))));
            }
        }
        let logo = logo_path(media, *console, game);
        if retroplay_domain::sixt::exists(&logo) {
            for k in scales {
                rest.push((logo.clone(), size((PANEL_W * k, LOGO_H * k))));
            }
        }
        let back = back_cover_path(media, *console, game);
        if retroplay_domain::sixt::exists(&back) {
            backs.push((back, size(COVER)));
        }
    }
    covers.extend(rest);
    covers.extend(backs);
    covers
}

/// A caixa da foto do cartucho na tela de inserir: o do SNES é deitado; o
/// do NES é em pé e ganha uma caixa mais alta para não ficar miúdo.
fn insert_photo_box(console: Console) -> (f32, f32) {
    let (cw, ch) = (CARTRIDGE_BOX.0 as f32, CARTRIDGE_BOX.1 as f32);
    if console == Console::Nes {
        (cw, 360.0)
    } else {
        (cw, ch)
    }
}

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
    /// Opções → Informações técnicas.
    TechInfo { back: Box<Screen> },
    /// "Insira um cartucho": a tela do Zaparoo. No modo Zaparoo é a tela
    /// inicial (`back` = None); fora dele aparece quando um cartão encosta,
    /// e B volta para `back`.
    InsertCard { back: Option<Box<Screen>> },
    /// O jogo fechou: o cartucho sai do console e a tela diz quanto tempo
    /// foi. Depois, `next`.
    Eject { console: Console, game: PathBuf, title: String, lines: (String, String), next: Box<Screen> },
    /// A ficha do jogo (START na lista): primeira execução, tempo, últimas
    /// partidas e o selo "Zerado".
    History { console: Console, game: PathBuf, title: String },
    /// O manual do jogo, uma imagem por página (`assets/<console>/manual/`).
    Manual { title: String, pages: Vec<PathBuf>, page: usize },
    /// Configurações → Reindexar jogos: a pasta sendo lida, o que mudou e
    /// as capas novas sendo preparadas, com progresso. Ao fim, A abre a
    /// lista; B a qualquer hora deixa o resto em segundo plano.
    Reindex,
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
    Scanlines,
    Stats,
    Zaparoo,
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
        Opt::Scanlines,
        Opt::Stats,
        Opt::Zaparoo,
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
}

/// O andamento de "Reindexar jogos".
#[derive(Debug, Clone, Default)]
pub struct Reindex {
    /// A pasta foi lida: total de jogos, quantos entraram e quantos saíram.
    pub found: Option<(usize, usize, usize)>,
    /// Quando as miniaturas começaram a sair (para a estimativa de tempo).
    making_since: std::cell::Cell<Option<f32>>,
}

pub struct Menu {
    pub lib: Library,
    pub reindex: Reindex,
    media_root: PathBuf,
    /// Manual de cada jogo, procurado uma vez só (a lista não varre o disco a cada quadro).
    manuals: std::cell::RefCell<HashMap<PathBuf, Option<Vec<PathBuf>>>>,
    infos: HashMap<Console, InfoTable>,
    /// A última capa que ficou pronta (caminho e tamanho): fica na tela
    /// enquanto a da seleção nova abre na thread.
    last_cover: std::cell::RefCell<Option<(PathBuf, f32, f32)>>,
    /// O jogo que está mostrando a contracapa na lista (X). Vale só para
    /// ele: ao passar para outro, volta a capa frontal.
    back_shown: Option<PathBuf>,
    /// O que já se sabe do disco, para não perguntar a cada quadro (60
    /// `stat` por segundo por arquivo, no cartão ou na pasta da rede):
    /// arquivo existe?, as capas da vitrine do Zaparoo e a arte da mídia do
    /// jogo sendo inserido. Esvazia quando a biblioteca muda.
    files: std::cell::RefCell<HashMap<PathBuf, bool>>,
    /// A pasta das histórias (`history/`); sem ela (testes), nada é lido
    /// nem gravado.
    pub history_dir: Option<PathBuf>,
    /// As histórias já lidas, por jogo.
    histories: std::cell::RefCell<HashMap<PathBuf, History>>,
    /// O dia de hoje, se o relógio está certo. O sistema atualiza.
    pub today: Option<Date>,
    /// O selo tirado por último: carimbar de novo devolve a data.
    unstamped: Option<(PathBuf, Option<Date>)>,
    /// Quando o selo foi carimbado (animação).
    stamped_at: Option<f32>,
    showcase: std::cell::RefCell<Option<std::rc::Rc<Vec<PathBuf>>>>,
    insert_art: std::cell::RefCell<Option<(PathBuf, MediaArt)>>,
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
    wifi_sel: usize,
    osk: Osk,
    osk_err: Option<&'static str>,
    /// Recado na linha de baixo das opções ("senha do SSH trocada").
    pub note: Option<String>,
    /// Cartão encostado, esperando o launcher do Zaparoo (desde quando).
    card_reading: Option<f32>,
    /// A escala do painel do jogo nesta saída (`panel_scale`).
    pub panel_scale: f32,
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
            reindex: Reindex::default(),
            media_root: media_root.to_path_buf(),
            manuals: Default::default(),
            infos,
            last_cover: Default::default(),
            back_shown: None,
            files: Default::default(),
            history_dir: None,
            histories: Default::default(),
            today: None,
            unstamped: None,
            stamped_at: None,
            showcase: Default::default(),
            insert_art: Default::default(),
            screen: Screen::Boot,
            panel_scale: 1.0,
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
        // Um `.sixt` pode ter sido trocado pela rede: lê os índices de novo.
        retroplay_domain::sixt::forget();
        self.manuals.borrow_mut().clear();
        self.files.borrow_mut().clear();
        self.histories.borrow_mut().clear();
        self.showcase.replace(None);
        self.insert_art.replace(None);
    }

    /// O jogo selecionado na lista atual (para o `shot scroll`).
    pub fn selected_index(&self) -> usize {
        self.lib.consoles.get(self.console).and_then(|(t, _)| self.sel.get(t)).map_or(0, |s| s.0)
    }

    /// "Reindexar jogos" apertado: a tela de progresso, até a pasta chegar.
    pub fn start_reindex(&mut self, now: f32) {
        self.reindex = Reindex::default();
        self.go(Screen::Reindex, now);
    }

    /// A pasta lida de novo chegou (`Action::Rescan`): troca a biblioteca,
    /// conta o que mudou e começa a preparar as capas que faltam, com mais
    /// núcleos (ninguém está rolando a lista).
    pub fn reindexed(&mut self, lib: Library) {
        let paths = |l: &Library| -> std::collections::HashSet<PathBuf> {
            l.consoles.iter().flat_map(|(_, g)| g).map(|g| g.path.clone()).collect()
        };
        let (old, new) = (paths(&self.lib), paths(&lib));
        let added = new.difference(&old).count();
        let removed = old.difference(&new).count();
        self.set_library(lib);
        self.reindex.found = Some((new.len(), added, removed));
        self.warm_art(crate::thumbs::REINDEX_WORKERS);
    }

    /// A reindexação terminou (pasta lida e capas prontas)?
    fn reindex_done(&self) -> bool {
        self.reindex.found.is_some() && crate::thumbs::progress() == crate::thumbs::Progress::Idle
    }

    /// Prepara em segundo plano as miniaturas da arte dos jogos em `.sixt`
    /// nos tamanhos em que as telas pedem: a capa da lista primeiro (é o
    /// que rola), depois a da tela de inserir, o cartucho, a logo do painel
    /// e a contracapa. A arte de `assets/` já vem no tamanho do `retroplay import`.
    pub fn warm_art(&self, workers: usize) {
        let games: Vec<(Console, PathBuf)> = self
            .lib
            .consoles
            .iter()
            .flat_map(|(_, g)| g)
            .filter(|g| retroplay_domain::sixt::is_sixt(&g.path))
            .map(|g| (g.console, g.path.clone()))
            .collect();
        if games.is_empty() {
            return;
        }
        let media = self.media_root.clone();
        let scale = self.panel_scale;
        crate::thumbs::warm(move || art_jobs(&media, &games, &[scale]), workers);
    }

    /// `path.is_file()`, lembrado.
    fn is_file(&self, path: &Path) -> bool {
        *self.files.borrow_mut().entry(path.to_path_buf()).or_insert_with(|| path.is_file())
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

    /// A contracapa de `game`, se ele tiver (do `.sixt` ou de `assets/`).
    fn back_of(&self, console: Console, game: &Path) -> Option<PathBuf> {
        let back = back_cover_path(&self.media_root, console, game);
        // A de dentro do `.sixt` só vem se existe.
        (retroplay_domain::sixt::split(&back).is_some() || self.is_file(&back)).then_some(back)
    }

    /// A história de `game` (com cache; vazia se nunca foi jogado).
    fn history_of(&self, console: Console, game: &Path) -> History {
        let Some(dir) = &self.history_dir else {
            return History::default();
        };
        let mut cache = self.histories.borrow_mut();
        if let Some(h) = cache.get(game) {
            return h.clone();
        }
        let h = History::load(&history_path(dir, console, game)).unwrap_or_else(|e| {
            log::warn!("história de {}: {e}", game.display());
            History::default()
        });
        cache.insert(game.to_path_buf(), h.clone());
        h
    }

    /// Põe ou tira o selo "Zerado" de `game` e grava.
    fn toggle_beaten(&mut self, console: Console, game: &Path, now: f32) {
        let Some(path) = self.history_dir.as_ref().map(|d| history_path(d, console, game)) else {
            return;
        };
        // Lê do disco, não do cache: com erro de leitura não grava por cima.
        let saved = History::load(&path).and_then(|mut h| {
            if h.beaten {
                self.unstamped = Some((game.to_path_buf(), h.beaten_on));
                (h.beaten, h.beaten_on) = (false, None);
            } else {
                let before = self.unstamped.take().filter(|(g, _)| g == game).and_then(|(_, d)| d);
                (h.beaten, h.beaten_on) = (true, before.or(self.today));
            }
            h.save(&path).map(|_| h)
        });
        match saved {
            Ok(h) => {
                self.stamped_at = h.beaten.then_some(now);
                self.histories.borrow_mut().insert(game.to_path_buf(), h);
            }
            Err(e) => log::warn!("não deu para gravar {}: {e}", path.display()),
        }
    }

    /// O jogo fechou depois de `played` segundos: o cartucho sai, e então
    /// vem `next`.
    pub fn eject(&mut self, console: Console, game: PathBuf, played: u64, next: Screen, now: f32) {
        self.histories.borrow_mut().remove(&game);
        let h = self.history_of(console, &game);
        let lines = if played < retroplay_domain::history::MIN_PLAY_S {
            Default::default()
        } else {
            let first = if h.plays == 1 { "Agora ele tem história" } else { "" };
            (format!("Você jogou {}", duration(played)), first.to_string())
        };
        let title = retroplay_domain::library::display_title(&game);
        self.go(Screen::Eject { console, game, title, lines, next: Box::new(next) }, now);
    }

    /// O som que a tela de agora pede e há quantos segundos ela abriu.
    pub fn sound_cue(&self, now: f32) -> Option<(Sfx, f32)> {
        match self.screen {
            Screen::Insert { .. } => Some((Sfx::Insert, now - self.since)),
            Screen::Eject { .. } => Some((Sfx::Eject, now - self.since)),
            _ => None,
        }
    }

    /// Troca entre a capa e a contracapa do jogo selecionado na lista.
    pub fn flip_cover(&mut self) {
        let i = self.selected_index();
        let Some((console, path)) = self.current().and_then(|(_, g)| g.get(i)).map(|g| (g.console, g.path.clone())) else {
            return;
        };
        self.back_shown = match &self.back_shown {
            Some(_) => None,
            None => self.back_of(console, &path).map(|_| path),
        };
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
                // Mudou de jogo: volta a capa frontal.
                if self.back_shown.is_some() && self.back_shown.as_ref() != games.get(sel).map(|g| &g.path) {
                    self.back_shown = None;
                }
                if pressed.held(Joypad::X) {
                    self.flip_cover();
                    return None;
                }

                if pressed.held(Joypad::START) {
                    if let Some(g) = games.get(sel) {
                        let s = Screen::History { console: g.console, game: g.path.clone(), title: g.title.clone() };
                        self.stamped_at = None;
                        self.go(s, now);
                    }
                    return None;
                }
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
                    Opt::Scanlines => {
                        self.cfg.scanlines = !self.cfg.scanlines;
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
                    Opt::Rescan if pressed.held(Joypad::A) => {
                        self.start_reindex(now);
                        return Some(Action::Rescan);
                    }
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
            Screen::Eject { next, .. } => {
                if t >= EJECT_S || pressed.held(Joypad::A) || pressed.held(Joypad::B) {
                    self.go(*next, now);
                }
            }
            Screen::History { console, game, title } => {
                if pressed.held(Joypad::A) {
                    self.go(Screen::Insert { console, game, title }, now);
                } else if pressed.held(Joypad::B) || pressed.held(Joypad::START) {
                    self.go(Screen::Games, now);
                } else if pressed.held(Joypad::X) {
                    self.toggle_beaten(console, &game, now);
                }
            }
            Screen::Reindex => {
                let done = self.reindex_done();
                if pressed.held(Joypad::B) || (done && (pressed.held(Joypad::A) || pressed.held(Joypad::START))) {
                    self.go(Screen::Games, now);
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
            Screen::Insert { console, game, title } => {
                let line = self.history_of(*console, game).headline();
                self.draw_insert(p, Sfx::Insert, t, *console, game, title, (&line, ""));
            }
            Screen::Eject { console, game, title, lines, .. } => {
                let (a, b) = (lines.0.as_str(), lines.1.as_str());
                self.draw_insert(p, Sfx::Eject, t, *console, game, title, (a, b));
            }
            Screen::History { console, game, title } => self.draw_history(p, now, *console, game, title),
            Screen::Options { .. } => self.draw_options(p),
            Screen::Wifi { .. } => self.draw_wifi(p),
            Screen::Keyboard { kb, .. } => self.draw_keyboard(p, kb, t),
            Screen::FirstBoot => Self::draw_first_boot(p),
            Screen::Manual { title, pages, page } => Self::draw_manual(p, title, pages, *page),
            Screen::About { .. } => Self::draw_about(p),
            Screen::Reindex => self.draw_reindex(p, now),
            Screen::TechInfo { .. } => self.draw_tech(p),
            Screen::InsertCard { back } => self.draw_insert_card(p, now, back.is_none()),
        }
    }

    /// A logo do SixteeN Pi: "SixteeN Pi" em vermelho com a faixa
    /// "RETROCONSOLE SYSTEM" embaixo (PNG embutido, fundo transparente, as
    /// letras da faixa vazadas). Centrada em (cx, cy); em `scale` 1.0 ela tem
    /// 560 px de largura (a tela de boot).
    fn logo(p: &mut Painter, cx: f32, cy: f32, scale: f32) {
        let w = LOGO_W * scale;
        // Pequena, a faixa de baixo vira borrão: fica só o nome, um pouco
        // maior, no mesmo centro.
        let (img, w, h) = if w < LOGO_SMALL_W {
            let w = w * 1.15;
            (icons::LOGO_WORD, w, w / LOGO_WORD_ASPECT)
        } else {
            (icons::LOGO, w, w / LOGO_ASPECT)
        };
        p.embedded(img, (cx - w / 2.0).round(), (cy - h / 2.0).round(), w, h);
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
                // Os Extras mostram, no lugar da foto, os consoles que reúnem.
                self.draw_extras_icons(p, bx, by, bw, bh)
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

    /// As fotos de todos os consoles dos Extras (NES, Mega Drive, Game Boy),
    /// tenham jogos ou não: duas em cima e a terceira centralizada embaixo.
    /// `None` se não há nenhum.
    fn draw_extras_icons(&self, p: &mut Painter, x: f32, y: f32, w: f32, h: f32) -> Option<()> {
        let consoles: Vec<Console> = Console::ALL.into_iter().filter(|c| Tab::of(*c) == Tab::Extras).collect();
        let n = consoles.len();
        if n == 0 {
            return None;
        }
        let (cols, rows) = match n {
            1 => (1, 1),
            2 => (2, 1),
            _ => (2, 2),
        };
        let (cw, ch) = (w / cols as f32, h / rows as f32);
        let pad = 4.0;
        for (i, c) in consoles.iter().enumerate().take(4) {
            let (col, row) = (i % cols, i / cols);
            // A última linha, se incompleta, fica centralizada.
            let in_row = (n - row * cols).min(cols);
            let x0 = x + (cols - in_row) as f32 * cw / 2.0 + col as f32 * cw;
            let y0 = y + row as f32 * ch;
            let img = self.media_root.join("consoles").join(format!("{}.png", c.dir_name()));
            if p.image(&img, x0 + pad, y0 + pad, cw - 2.0 * pad, ch - 2.0 * pad, 0.0).is_none() {
                let (top, bottom) = tag_color(*c);
                p.grad(x0 + 14.0, y0 + 14.0, cw - 28.0, ch - 28.0, top, bottom);
            }
        }
        Some(())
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
                            Theme::Night => "noite",
                        }
                        .to_string(),
                        true,
                    )),
                ),
                Opt::Curve => ("Curva da tela (TV de tubo)", on_off(self.cfg.curve, "ligada", "desligada")),
                Opt::Scanlines => ("Scanlines", on_off(self.cfg.scanlines, "ligadas", "desligadas")),
                Opt::Stats => ("Mostrar FPS e temperatura", on_off(self.cfg.show_stats, "ligado", "desligado")),
                Opt::Zaparoo => ("Modo Zaparoo (só cartão NFC)", on_off(self.cfg.zaparoo_mode, "ligado", "desligado")),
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
                Theme::Night => "Preto quase puro e um só destaque, para TV no escuro.",
            },
            Opt::Curve => "Só na imagem do jogo: bordas abauladas e cantos arredondados, como numa TV de tubo.",
            Opt::Scanlines => "Só na imagem do jogo: linhas bem suaves, como numa TV de tubo.",
            Opt::Stats => "No jogo, pequeno no canto de cima (na barra preta em 4:3).",
            Opt::Zaparoo => "Sem listas: o jogo liga e desliga pelo cartão NFC.",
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
            p.text("Segure START + SELECT por 3 s para as configurações", 16.0, W / 2.0, 670.0, pal::GREY(), Align::Center);
            let hold = self.hold_since.map(|s| (now - s) / ZAP_OPTIONS_HOLD_S).unwrap_or(0.0);
            if hold > 0.0 {
                let (bw, by) = (360.0, 698.0);
                p.fill((W - bw) / 2.0, by, bw, 6.0, pal::SEL());
                p.fill((W - bw) / 2.0, by, bw * hold.min(1.0), 6.0, pal::LILAC());
            }
        } else {
            Self::hint(p, &[("B", "voltar", pal::PURPLE()), ("SELECT", "configurações", pal::SOFT())], W / 2.0 - 150.0, 670.0);
        }
    }

    /// A espera do cartão, com o esqueleto da tela do cartucho entrando: o
    /// console no mesmo lugar, de slot vazio, e o Zaparoo onde o cartucho vai
    /// aparecer. Ao lado, o convite; embaixo, as capas da biblioteca passando
    /// devagar, com a moldura da lista.
    fn zap_showcase(&self, p: &mut Painter, now: f32) {
        Self::logo(p, W / 2.0, 44.0, 0.26);
        // A hora e o Zaparoo no canto, como a hora e os controles na escolha
        // do console.
        let right = W - 56.0;
        if !self.clock.is_empty() {
            p.text(&self.clock, 36.0, right, 30.0, pal::LIGHT(), Align::Right);
        }
        let (state, dot) = if self.zaparoo_online {
            ("Zaparoo conectado", Color::RGB(0x6F, 0xD3, 0x8A))
        } else {
            ("Zaparoo desligado", Color::RGB(0xE0, 0x6B, 0x6B))
        };
        let sw = p.text(state, 18.0, right, 80.0, pal::GREY(), Align::Right);
        p.circle(right - sw - 14.0, 92.0, 5.0, dot);

        // O console, onde a tela seguinte o desenha com um cartucho de SNES.
        let (cx, slot_y) = (930.0, 371.5);
        let mouth_w = CARTRIDGE_BOX.0 as f32 + 28.0;
        Self::console_slot(p, Console::Snes, cx, slot_y, mouth_w, None);
        Self::slot_front(p, Console::Snes, cx, slot_y, mouth_w);
        let (by, br) = (252.0, 58.0);
        Self::nfc_waves(p, cx, by, br, br + 30.0, now, pal::LILAC());
        p.embedded(icons::ZAPAROO, cx - br, by - br, 2.0 * br, 2.0 * br);

        // O convite, com o filete roxo da lista.
        let (x, y) = (104.0, 262.0);
        p.fill(x, y, 4.0, 104.0, pal::PURPLE());
        p.text("Encoste o cartão", 46.0, x + 24.0, y - 4.0, pal::WHITE(), Align::Left);
        let (sub, c) = match self.zap_status_line(now) {
            Some(s) => (s, pal::LILAC()),
            None => ("no leitor NFC para começar a jogar".to_string(), pal::GREY()),
        };
        p.text(&sub, 24.0, x + 26.0, y + 66.0, c, Align::Left);

        self.zap_covers(p, now);
    }

    /// As capas da biblioteca (até 14, de todos os consoles) numa fileira
    /// que anda sem parar.
    fn zap_covers(&self, p: &mut Painter, now: f32) {
        let covers = self
            .showcase
            .borrow_mut()
            .get_or_insert_with(|| {
                std::rc::Rc::new(
                    self.lib
                        .consoles
                        .iter()
                        .flat_map(|(_, games)| {
                            games
                                .iter()
                                .step_by((games.len() / 8).max(1))
                                .map(|g| cover_path(&self.media_root, g.console, &g.path))
                        })
                        .filter(|p| retroplay_domain::sixt::exists(p))
                        .take(14)
                        .collect(),
                )
            })
            .clone();
        // Cada capa ocupa a própria largura: as em pé (NES, Mega Drive) não
        // deixam buraco ao lado das deitadas.
        const MAX: (f32, f32) = (240.0, 176.0);
        const B: f32 = 5.0;
        const GAP: f32 = 34.0;
        let sizes: Vec<(&PathBuf, f32, f32)> =
            covers.iter().filter_map(|c| p.image_size(c, MAX).map(|(w, h)| (c, w, h))).collect();
        let total: f32 = sizes.iter().map(|(_, w, _)| w + GAP).sum();
        if total <= 0.0 {
            return;
        }
        let base = 646.0;
        let mut x = -(now * 18.0).rem_euclid(total);
        for (c, w, h) in sizes.iter().cycle() {
            if x > W + B {
                break;
            }
            if x + w + B > 0.0 {
                let y = base - h;
                p.fill(x - B, y + h + B, w + 2.0 * B, 6.0, Color::RGBA(0, 0, 0, 70));
                p.frame(x - B, y - B, w + 2.0 * B, h + 2.0 * B, 1.0, pal::SEL(), pal::SLOT());
                p.image_at(c, MAX, x, y, pal::WHITE());
            }
            x += w + GAP;
        }
    }

    /// Uma etapa da reindexação: a bolinha (feita, andando ou esperando), o
    /// nome e o estado à direita.
    fn reindex_step(p: &mut Painter, y: f32, state: u8, name: &str, status: &str, now: f32) {
        let (x, cx) = (330.0, 312.0);
        let cy = y + 15.0;
        match state {
            // Feita: o disco roxo com um visto.
            2 => {
                p.circle(cx, cy, 13.0, pal::PURPLE());
                p.line(cx - 6.0, cy, cx - 1.5, cy + 5.0, 3.0, pal::WHITE());
                p.line(cx - 1.5, cy + 5.0, cx + 6.5, cy - 5.0, 3.0, pal::WHITE());
            }
            // Andando: o lilás pulsando.
            1 => {
                let k = 0.5 + 0.5 * (now * 4.0).sin();
                p.circle(cx, cy, 13.0, pal::SEL());
                p.circle(cx, cy, 6.0 + 4.0 * k, pal::LILAC());
            }
            _ => p.circle(cx, cy, 13.0, pal::SEL()),
        }
        let c = if state == 0 { pal::DARK() } else { pal::LIGHT() };
        p.text(name, 24.0, x + 10.0, y, c, Align::Left);
        p.text(status, 22.0, 970.0, y + 2.0, if state == 2 { pal::GREY() } else { pal::LILAC() }, Align::Right);
    }

    fn draw_reindex(&self, p: &mut Painter, now: f32) {
        use crate::thumbs::Progress;
        Self::logo(p, W / 2.0, 70.0, 0.4);
        let done = self.reindex_done();
        let title = if done { "Jogos reindexados" } else { "Reindexando jogos" };
        p.text(title, 34.0, W / 2.0, 150.0, pal::WHITE(), Align::Center);

        // 1. A pasta.
        let (st, status, detail) = match self.reindex.found {
            None => (1, "lendo…".to_string(), None),
            Some((total, added, removed)) => {
                let mut d = Vec::new();
                if added > 0 {
                    d.push(if added == 1 { "1 novo".to_string() } else { format!("{added} novos") });
                }
                if removed > 0 {
                    d.push(if removed == 1 { "1 saiu".to_string() } else { format!("{removed} saíram") });
                }
                let detail = if d.is_empty() { "nada mudou".to_string() } else { d.join(" · ") };
                (2, if total == 1 { "1 jogo".to_string() } else { format!("{total} jogos") }, Some(detail))
            }
        };
        Self::reindex_step(p, 250.0, st, "Lendo a pasta de jogos", &status, now);
        if let Some(d) = detail {
            p.text(&d, 18.0, 340.0, 286.0, pal::GREY(), Align::Left);
        }

        // 2. As capas.
        let prog = crate::thumbs::progress();
        let (st, status) = match (self.reindex.found, prog) {
            (None, _) => (0, String::new()),
            (Some(_), Progress::Counting) => (1, "conferindo…".to_string()),
            (Some(_), Progress::Making { done, total }) => (1, format!("{done} de {total}")),
            (Some(_), Progress::Idle) => (2, "prontas".to_string()),
        };
        Self::reindex_step(p, 350.0, st, "Preparando as capas", &status, now);
        // A barra: cheia quando acaba; andando, com a estimativa de tempo.
        let (bx, by, bw, bh) = (340.0, 396.0, 630.0, 12.0);
        let frac = match (st, prog) {
            (2, _) => 1.0,
            (_, Progress::Making { done, total }) if total > 0 => done as f32 / total as f32,
            _ => 0.0,
        };
        p.fill(bx, by, bw, bh, pal::SEL());
        if frac > 0.0 {
            p.fill(bx, by, (bw * frac).round().max(bh), bh, pal::PURPLE());
        }
        let note = match prog {
            Progress::Making { done, total } if total > 0 && done < total => {
                let since = match self.reindex.making_since.get() {
                    Some(t) => t,
                    None => {
                        self.reindex.making_since.set(Some(now));
                        now
                    }
                };
                let pct = (frac * 100.0).floor() as u32;
                let el = now - since;
                if done >= 3 && el > 2.0 {
                    let left = (el / done as f32 * (total - done) as f32).ceil() as u32;
                    let eta = if left < 60 { "menos de 1 min".to_string() } else { format!("~{} min", left.div_ceil(60)) };
                    format!("{pct}% · {eta} · capas em alta resolução são reduzidas uma vez só")
                } else {
                    format!("{pct}% · capas em alta resolução são reduzidas uma vez só")
                }
            }
            _ if st == 2 => "a lista vai rolar sem esperar as capas".to_string(),
            _ => String::new(),
        };
        if !note.is_empty() {
            p.text(&note, 18.0, bx, by + 24.0, pal::GREY(), Align::Left);
        }

        if done {
            Self::hint(p, &[("A", "ver os jogos", pal::PURPLE())], W / 2.0 - 90.0, 620.0);
        } else {
            Self::hint(p, &[("B", "continuar em segundo plano", pal::PURPLE())], W / 2.0 - 160.0, 620.0);
        }
    }

    fn draw_about(p: &mut Painter) {
        Self::logo(p, W / 2.0, 136.0, 0.6);
        p.text(concat!("Versão ", env!("CARGO_PKG_VERSION")), 20.0, W / 2.0, 220.0, pal::GREY(), Align::Center);
        p.text(
            "Super Nintendo, NES, Mega Drive e Game Boy numa TV de tubo,",
            22.0,
            W / 2.0,
            262.0,
            pal::LIGHT(),
            Align::Center,
        );
        p.text("com o sinal de cada console como era na época.", 22.0, W / 2.0, 292.0, pal::LIGHT(), Align::Center);
        let rows = [
            ("Emuladores", "snes9x, fceumm, picodrive e gambatte (libretro)"),
            ("Imagem", "a curva do tubo do SixteeN"),
            ("Cartões NFC", "Zaparoo Core"),
            ("Fonte", "Varela Round (licença OFL)"),
            ("Fotos dos consoles", "Evan-Amos (domínio público)"),
            ("Família", "SixteeN (SNES)"),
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
        // ela, logo com branco (NES) sai toda escura.
        let light = consoles.join(format!("{}_logo_light.png", tab.dir_name()));
        let (logo, tint) = if self.is_file(&light) {
            (light, pal::WHITE())
        } else {
            let t = if matches!(tab, Tab::Console(Console::Nes)) { pal::INK() } else { pal::WHITE() };
            (consoles.join(format!("{}_logo.png", tab.dir_name())), t)
        };
        let drawn = p
            .image_size(&logo, (220.0, 44.0))
            .and_then(|(lw, lh)| p.image_at(&logo, (220.0, 44.0), 48.0, 14.0 + (44.0 - lh) / 2.0, tint).map(|_| (48.0, lw)));
        match drawn {
            Some((lx, lw)) => {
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
            let console = g.console;
            let back = self.back_shown.as_ref().filter(|b| **b == g.path).and_then(|_| self.back_of(console, &g.path));
            let cover = back.unwrap_or_else(|| cover_path(&self.media_root, console, &g.path));
            let wanted = cover.clone();
            // A capa abre numa thread (decodificar o PNG no Pi 3 trava a
            // lista): enquanto a nova não fica pronta, a anterior continua.
            let (cover, iw, ih, ready) = match p.probe_image(&cover, COVER.0, COVER.1) {
                Async::Ready(_, w, h) => {
                    *self.last_cover.borrow_mut() = Some((cover.clone(), w as f32, h as f32));
                    (cover, w as f32, h as f32, true)
                }
                Async::Loading => match self.last_cover.borrow().clone() {
                    Some((prev, w, h)) => (prev, w, h, true),
                    None => (cover, NO_COVER_W, COVER.1, false),
                },
                Async::Missing => (cover, NO_COVER_W, COVER.1, false),
            };
            // Só as capas da seleção e das vizinhas ficam abertas e na memória
            // (e a pedida agora: a contracapa não está entre as vizinhas, e
            // sem ela aqui a abertura era cancelada a cada quadro).
            let keep: Vec<PathBuf> = (sel.saturating_sub(3)..(sel + 4).min(games.len()))
                .filter_map(|i| games.get(i))
                .map(|g| cover_path(&self.media_root, g.console, &g.path))
                .collect();
            for n in &keep {
                p.prefetch_image(n, COVER.0, COVER.1);
            }
            let keep_refs: Vec<&Path> = keep.iter().map(|k| k.as_path()).chain([cover.as_path(), wanted.as_path()]).collect();
            p.assets.evict_sized((COVER.0 as u32, COVER.1 as u32), &keep_refs);
            let user = self.infos.get(&console).and_then(|t| t.get(&g.path));
            let info = retroplay_domain::infodb::game_info(console, &g.path, user);
            let x = (col_x + col_w / 2.0 - iw / 2.0).round();
            let y = LIST_TOP + 8.0;
            // Moldura igual nos quatro lados (um filete claro por fora e o
            // preto do slot), e uma sombra curta só embaixo.
            const B: f32 = 7.0;
            p.fill(x - B, y + ih + B, iw + 2.0 * B, 8.0, Color::RGBA(0, 0, 0, 70));
            p.frame(x - B, y - B, iw + 2.0 * B, ih + 2.0 * B, 1.0, pal::SEL(), pal::SLOT());
            if !ready || p.image_at(&cover, COVER, x, y, pal::WHITE()).is_none() {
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
            // Ao lado do ano e da editora, o tempo de jogo; editora comprida
            // é cortada para ele caber.
            let h = self.history_of(console, &g.path);
            let mine = if h.plays > 0 {
                format!(" · {} com você", duration(h.seconds))
            } else {
                " · você ainda não jogou".to_string()
            };
            let room = W - 24.0 - (x + 18.0) - p.assets.measure(&mine, 18.0);
            let mut n = 46;
            while n > 8 && p.assets.measure(&short(&first, n), 18.0) > room {
                n -= 1;
            }
            let fw = p.text(&short(&first, n), 18.0, x + 18.0, ty + 34.0, pal::GREY(), Align::Left);
            p.text(&mine, 18.0, x + 14.0 + fw, ty + 34.0, pal::LILAC(), Align::Left);
            // O selo no canto de baixo da capa, passando da borda.
            if h.beaten {
                let date = h.beaten_on.map(Date::short);
                p.stamp(x + iw + 2.0 * B - 82.0, y + ih + B - 26.0, 1.0, date.as_deref());
            }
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
        // Na mesma linha: o manual e a contracapa, o que o jogo tiver.
        let mut extra = Vec::new();
        if has_manual {
            extra.push(("Y", "manual", pal::PURPLE()));
        }
        if games.get(sel).is_some_and(|g| self.back_of(g.console, &g.path).is_some()) {
            let back = games.get(sel).map(|g| &g.path) == self.back_shown.as_ref();
            extra.push(("X", if back { "capa frontal" } else { "contracapa" }, pal::PURPLE()));
        }
        extra.push(("START", "história", pal::SOFT()));
        Self::hint(p, &extra, LIST_W + 40.0, 616.0);
    }

    /// A ficha do jogo.
    fn draw_history(&self, p: &mut Painter, now: f32, console: Console, game: &Path, title: &str) {
        let h = self.history_of(console, game);
        let info = retroplay_domain::infodb::game_info(console, game, self.infos.get(&console).and_then(|t| t.get(game)));
        // O cartucho inteiro à esquerda. A foto abre numa thread: a
        // original é grande e pararia a tela.
        let (bx, by, bw, bh) = HISTORY_CART;
        let rect = match media_art(&self.media_root, console, game) {
            MediaArt::Photo(path) => match p.image_async(&path, bx, by, bw, bh) {
                Async::Ready(_, w, h) => Some((w as f32, h as f32)),
                _ => None,
            },
            MediaArt::Generic { label } => {
                let (w, h) = match console {
                    Console::Nes => (bw * 0.75, bw * 0.835),
                    _ => (bw * 0.9, bw * 0.715),
                };
                let (x, y) = (bx + (bw - w) / 2.0, by + (bh - h) / 2.0);
                Self::generic_cart(p, console, label.as_deref(), title, x, y, w, h);
                Some((w, h))
            }
        };
        if let (true, Some((w, ch))) = (h.beaten, rect) {
            // Carimbado agora: ele chega maior e assenta.
            let k = self.stamped_at.map_or(1.0, |at| ((now - at) / STAMP_S).clamp(0.0, 1.0));
            let date = h.beaten_on.map(Date::short);
            let (cx, cy) = (bx + (bw + w) / 2.0 - 128.0, by + (bh + ch) / 2.0 - 34.0);
            p.stamp(cx, cy, 1.0 + 0.7 * (1.0 - k) * (1.0 - k), date.as_deref());
        }

        let x = 640.0;
        let max_w = W - 40.0 - x;
        let name = wrap(p, title, 34.0, max_w, 1).pop().unwrap_or_default();
        p.text(&name, 34.0, x, 82.0, pal::WHITE(), Align::Left);
        let sub = insert_sub(info.as_ref(), console, game);
        let sub = if sub.is_empty() { label(console).to_string() } else { format!("{} · {sub}", label(console)) };
        p.text(&short(&sub, 56), 20.0, x, 132.0, pal::GREY(), Align::Left);
        if h.plays == 0 {
            p.text("Ainda sem história", 28.0, x, 206.0, pal::LIGHT(), Align::Left);
            p.text("Ela começa na primeira vez que você jogar.", 20.0, x, 252.0, pal::GREY(), Align::Left);
        } else {
            let first = h.first.map_or("Primeira execução sem data".into(), |d| format!("Primeira execução: {}", d.long()));
            p.text(&first, 22.0, x, 190.0, pal::LILAC(), Align::Left);
            p.text(&duration(h.seconds), 46.0, x, 224.0, pal::WHITE(), Align::Left);
            let plays = if h.plays == 1 { "em 1 partida".to_string() } else { format!("em {} partidas", h.plays) };
            p.text(&plays, 20.0, x, 290.0, pal::GREY(), Align::Left);
            // O seu tempo ao lado dos do HowLongToBeat.
            let mut bars = vec![("Você", h.seconds, pal::LILAC())];
            if let Some(i) = &info {
                let mut add = |name, min: Option<u32>| bars.extend(min.map(|m| (name, m as u64 * 60, pal::DARK())));
                add("Principal", i.main_min);
                add("Completo", i.extra_min);
            }
            if bars.len() > 1 {
                let top = bars.iter().map(|b| b.1).max().unwrap_or(1).max(1);
                for (i, (name, secs, color)) in bars.iter().enumerate() {
                    let y = 352.0 + i as f32 * 30.0;
                    let w = (380.0 * *secs as f32 / top as f32).max(2.0).round();
                    p.text(name, 17.0, x, y - 4.0, pal::GREY(), Align::Left);
                    p.fill(x + 90.0, y, w, 14.0, *color);
                    p.text(&duration(*secs), 16.0, x + 102.0 + w, y - 3.0, pal::LIGHT(), Align::Left);
                }
            }
            p.text("Últimas partidas", 18.0, x, 468.0, pal::LILAC(), Align::Left);
            for (i, play) in h.last.iter().enumerate() {
                let y = 500.0 + i as f32 * 28.0;
                let day = play.date.map_or("sem data".into(), |d| d.relative(self.today));
                p.text(&day, 18.0, x, y, pal::GREY(), Align::Left);
                p.text(&duration(play.seconds), 18.0, x + 240.0, y, pal::LIGHT(), Align::Left);
            }
        }
        let mark = if h.beaten { "desmarcar zerado" } else { "marcar como zerado" };
        let (c, y) = (pal::PURPLE(), 636.0);
        Self::hint(p, &[("A", "jogar", c), ("X", mark, c), ("B", "voltar", c)], x, y);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_insert(&self, p: &mut Painter, sfx: Sfx, t: f32, console: Console, game: &Path, title: &str, lines: (&str, &str)) {
        let user = self.infos.get(&console).and_then(|t| t.get(game));
        let art = {
            let mut cache = self.insert_art.borrow_mut();
            match cache.as_ref() {
                Some((g, art)) if g == game => art.clone(),
                _ => {
                    let art = media_art(&self.media_root, console, game);
                    *cache = Some((game.to_path_buf(), art.clone()));
                    art
                }
            }
        };
        let sub = insert_sub(user, console, game);
        draw_insert_screen(p, &self.media_root, sfx, t, console, game, &art, title, &sub, lines);
    }
}

/// "Ano · editora" do jogo, para a tela de "insira" (vazio sem infos).
pub fn insert_sub(user: Option<&retroplay_domain::info::GameInfo>, console: Console, game: &Path) -> String {
    retroplay_domain::infodb::game_info(console, game, user)
        .map(|i| [i.year, i.publisher].into_iter().flatten().collect::<Vec<_>>().join(" · "))
        .unwrap_or_default()
}

/// A mídia entrando (o cartucho no slot), `t` segundos depois de escolher o
/// jogo. Também usada pelo jogo enquanto o core carrega. `art` é
/// `media_art(...)` do jogo, procurada uma vez (não a cada quadro). `sfx` diz
/// se o cartucho entra ou sai; `lines` vão embaixo do ano: a história e, na
/// saída, mais uma linha (na entrada, o lugar dela é do "Carregando…").
#[allow(clippy::too_many_arguments)]
pub fn draw_insert_screen(
    p: &mut Painter,
    media_root: &Path,
    sfx: Sfx,
    t: f32,
    console: Console,
    game: &Path,
    art: &MediaArt,
    title: &str,
    sub: &str,
    lines: (&str, &str),
) {
    Menu::draw_insert_art(p, media_root, sfx, t, console, game, art, title, sub, lines);
}

/// A caixa do cartucho na ficha do jogo (x, y, largura, altura).
const HISTORY_CART: (f32, f32, f32, f32) = (64.0, 110.0, 480.0, 440.0);

impl Menu {
    #[allow(clippy::too_many_arguments)]
    fn draw_insert_art(
        p: &mut Painter,
        media_root: &Path,
        sfx: Sfx,
        t: f32,
        console: Console,
        game: &Path,
        art: &MediaArt,
        title: &str,
        sub: &str,
        lines: (&str, &str),
    ) {
        // No alto, a logo do sistema, pequena.
        Self::logo(p, W / 2.0, 44.0, 0.26);
        // A capa do jogo à esquerda e o cartucho (ou o CD) entrando à direita;
        // sem capa, o cartucho fica sozinho no meio.
        let cover = cover_path(media_root, console, game);
        let cover_size = p.image_size(&cover, INSERT_COVER);
        let mid_y = 310.0;
        let cx = if cover_size.is_some() { 930.0 } else { W / 2.0 };
        if let Some((iw, ih)) = cover_size {
            let (x, y) = ((360.0 - iw / 2.0).round(), (mid_y - ih / 2.0).round());
            const B: f32 = 7.0;
            p.fill(x - B, y + ih + B, iw + 2.0 * B, 8.0, Color::RGBA(0, 0, 0, 70));
            p.frame(x - B, y - B, iw + 2.0 * B, ih + 2.0 * B, 1.0, pal::SEL(), pal::SLOT());
            p.image_at(&cover, INSERT_COVER, x, y, pal::WHITE());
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
        let (pw, ph) = insert_photo_box(console);
        let h = match &art {
            MediaArt::Photo(path) => p.image_size(path, (pw, ph)).map(|(_, ih)| ih).unwrap_or(ph),
            MediaArt::Generic { .. } => gh,
        };
        match console.media() {
            Media::Cartridge => {
                // A parte do cartucho que sobra fora do slot e o slot ficam
                // centrados na altura da capa.
                let visible = h * (1.0 - depth);
                // O cartucho anda nas batidas do som, e o console balança
                // quando ele encaixa.
                let (k, kick) = sfx.motion(t);
                let slot_y = mid_y + visible / 2.0 + kick;
                let y = slot_y - h + k * depth * h;
                let cart_w = match &art {
                    MediaArt::Photo(path) => p.image_size(path, (pw, ph)).map(|(iw, _)| iw).unwrap_or(pw),
                    MediaArt::Generic { .. } => gw,
                };
                let mouth_w = cart_w + 28.0;
                // Primeiro o console e a boca do slot (escura); o cartucho
                // desce por cima e afunda na boca; a borda da frente do slot
                // fica por cima dele. Assim ele entra, não passa por trás.
                Self::console_slot(p, console, cx, slot_y, mouth_w, None);
                p.clip(Some((0.0, 0.0, W, slot_y + SLOT_SINK)));
                match &art {
                    MediaArt::Photo(path) => {
                        if p.image_at(path, (pw, ph), cx - cart_w / 2.0, y, pal::WHITE()).is_none() {
                            Self::generic_cart(p, console, None, title, cx - gw / 2.0, y, gw, gh);
                        }
                    }
                    MediaArt::Generic { label } => {
                        Self::generic_cart(p, console, label.as_deref(), title, cx - gw / 2.0, y, gw, gh);
                    }
                }
                p.clip(None);
                Self::slot_front(p, console, cx, slot_y, mouth_w);
            }
        }
        // O nome e, embaixo, console, ano e editora, centrados na tela.
        p.text(&short(title, 48), 34.0, W / 2.0, 536.0, pal::LIGHT(), Align::Center);
        let line = if sub.is_empty() { label(console).to_string() } else { format!("{}  ·  {sub}", label(console)) };
        p.text(&short(&line, 60), 20.0, W / 2.0, 584.0, pal::GREY(), Align::Center);
        p.text(lines.0, 20.0, W / 2.0, 614.0, pal::LILAC(), Align::Center);
        if sfx == Sfx::Eject {
            p.text(lines.1, 17.0, W / 2.0, 648.0, pal::GREY(), Align::Center);
            return;
        }
        // "Carregando…" e uma barra que corre (não há como saber quanto falta,
        // então ela não finge uma porcentagem).
        p.text("Carregando…", 17.0, W / 2.0, 648.0, pal::GREY(), Align::Center);
        let (bw, bx, by) = (360.0, (W - 360.0) / 2.0, 682.0);
        p.fill(bx, by, bw, 6.0, Color::RGB(0x34, 0x32, 0x3f));
        let seg = bw * 0.3;
        let pos = (t * 0.7).fract();
        let x0 = bx + (bw + seg) * pos - seg;
        let (l, r) = (x0.max(bx), (x0 + seg).min(bx + bw));
        if r > l {
            p.fill(l, by, r - l, 6.0, pal::LILAC());
        }
    }

    /// Cores do console no slot: (plástico, borda de baixo, moldura da
    /// boca, detalhe).
    fn slot_colors(console: Console) -> (Color, Color, Color, Color) {
        let c = |r: u8, g: u8, b: u8| Color::RGB(r, g, b);
        match console {
            Console::Snes => (c(0xcf, 0xcd, 0xd3), c(0x9c, 0x9a, 0xa6), c(0x8c, 0x8a, 0x96), c(0x56, 0x44, 0xb8)),
            Console::Nes => (c(0x26, 0x26, 0x2a), c(0x10, 0x10, 0x12), c(0x4a, 0x4a, 0x50), c(0x16, 0x16, 0x18)),
            Console::Genesis => (c(0x1e, 0x1e, 0x21), c(0x0a, 0x0a, 0x0c), c(0x9e, 0xa0, 0xa8), c(0x2e, 0x2e, 0x33)),
            Console::Gb => (c(0x3c, 0x33, 0xa6), c(0x24, 0x1e, 0x6e), c(0x2e, 0x27, 0x86), c(0x34, 0x2c, 0x94)),
        }
    }

    /// O console atrás do slot e a boca (preta) por onde o cartucho entra,
    /// como o aparelho: as abas do SNES, o NES no estilo do Turbo Game (a
    /// faixa com as listras em asa e o nome), as ranhuras do Mega Drive e a
    /// tampa do Game Boy. `y` é o topo da boca.
    fn console_slot(p: &mut Painter, console: Console, cx: f32, y: f32, w: f32, margin: Option<f32>) {
        let (body, edge, lip, accent) = Self::slot_colors(console);
        let rgb = |r: u8, g: u8, b: u8| Color::RGB(r, g, b);
        let (m, bh) = match console {
            Console::Nes => (150.0, 128.0),
            Console::Snes => (90.0, 84.0),
            Console::Genesis => (150.0, 100.0),
            Console::Gb => (170.0, 116.0),
        };
        // Na barra do jogo todos têm a altura do NES.
        let bh = margin.map_or(bh, panel_body_h);
        let bw = w + margin.unwrap_or(m);
        let bx = cx - bw / 2.0;
        // A carcaça: plástico, uma luz no topo e a borda escura embaixo.
        p.fill(bx, y - 8.0, bw, bh, body);
        p.fill(bx, y - 8.0, bw, 3.0, Color::RGBA(255, 255, 255, 60));
        p.fill(bx, y - 8.0 + bh - 5.0, bw, 5.0, edge);
        match console {
            Console::Snes => {
                // Simples, como o NES: uma faixa com os botões lilases POWER
                // e RESET nas pontas e o nome no meio.
                let compact = margin.is_some();
                let (band_y, band_h) = if compact { (y + 36.0, 48.0) } else { (y + 30.0, 36.0) };
                p.fill(bx + 12.0, band_y, bw - 24.0, band_h, rgb(0xb4, 0xb2, 0xbe));
                p.fill(bx + 12.0, band_y, bw - 24.0, 2.0, Color::RGBA(255, 255, 255, 70));
                for side in [-1.0_f32, 1.0] {
                    let bxl = if side < 0.0 { bx + 28.0 } else { bx + bw - 28.0 - 100.0 };
                    p.fill(bxl, band_y + band_h / 2.0 - 8.0, 100.0, 16.0, accent);
                    p.fill(bxl, band_y + band_h / 2.0 - 8.0, 100.0, 3.0, Color::RGBA(255, 255, 255, 60));
                }
                let lh = band_h - 10.0;
                let lw = lh * LOGO_WORD_ASPECT;
                p.embedded(icons::LOGO_GRAY_WORD, (cx - lw / 2.0).round(), band_y + 5.0, lw, lh);
            }
            Console::Nes => {
                // A tampa de trás do slot, a grade do alto-falante à direita
                // e, na frente, a faixa de vidro escuro com a asa e o nome.
                p.fill(cx - w / 2.0, y - 6.0, w, 8.0, rgb(0x31, 0x31, 0x36));
                for i in 0..7 {
                    p.fill(cx + w / 2.0 + 22.0, y + i as f32 * 4.0 - 4.0, (bw / 2.0 - w / 2.0 - 40.0).max(0.0), 2.0, edge);
                }
                let (band_y, band_h) = (y + 40.0, 54.0);
                p.fill(bx + 12.0, band_y, bw - 24.0, band_h, accent);
                p.fill(bx + 12.0, band_y, bw - 24.0, 1.0, Color::RGBA(255, 255, 255, 40));
                // A asa: listras prateadas dos dois lados do nome, longas no
                // alto e curtas embaixo, como no Turbo Game.
                let silver = rgb(0xc4, 0xc6, 0xd0);
                for i in 0..6 {
                    let len = 96.0 - i as f32 * 13.0;
                    let sy = band_y + 8.0 + i as f32 * 7.0;
                    p.fill(cx - 98.0 - len, sy, len, 3.0, silver);
                    p.fill(cx + 98.0, sy, len, 3.0, silver);
                }
                p.text("SixteeN Pi", 34.0, cx, band_y + 8.0, rgb(0x2f, 0x7f, 0xe0), Align::Center);
            }
            Console::Genesis => {
                // O Mega Drive de cima: o anel em volta do slot, as ranhuras
                // nas pontas e, na frente, "16-BIT" dourado e o nome em prata.
                let ring = rgb(0x2a, 0x2a, 0x2f);
                p.fill(cx - w / 2.0 - 26.0, y - 8.0, w + 52.0, bh - 13.0, ring);
                p.fill(cx - w / 2.0 - 26.0, y - 8.0, w + 52.0, 2.0, Color::RGBA(255, 255, 255, 40));
                let side = (bx + 14.0, cx + w / 2.0 + 40.0);
                let gw = (cx - w / 2.0 - 40.0 - side.0).max(0.0);
                for i in 0..6 {
                    let ry = y + i as f32 * 9.0;
                    p.fill(side.0, ry, gw, 4.0, rgb(0x0c, 0x0c, 0x0e));
                    p.fill(side.1, ry, gw, 4.0, rgb(0x0c, 0x0c, 0x0e));
                }
                // No meio da frente, entre a boca e a borda de baixo.
                let px = 34.0;
                let ty = if margin.is_some() { (2.0 * y + 23.0 + bh - 13.0) / 2.0 - px * 0.6 } else { y + 36.0 };
                p.text("16-BIT", px, cx - w / 2.0 + 6.0, ty, rgb(0xd8, 0xb0, 0x4c), Align::Left);
                p.text("SixteeN Pi", px, cx + w / 2.0 - 6.0, ty, rgb(0xc8, 0xca, 0xd2), Align::Right);
            }
            Console::Gb => {
                // A traseira do Game Boy: o slot no alto com os parafusos e a
                // barra de metal, e a etiqueta cinza escura com o nome.
                p.fill(cx - w / 2.0 - 34.0, y - 8.0, w + 68.0, 40.0, accent);
                for s in [-1.0_f32, 1.0] {
                    let sx = cx + s * (w / 2.0 + 52.0);
                    p.circle(sx, y + 8.0, 8.0, edge);
                    p.circle(sx, y + 8.0, 4.0, rgb(0x9a, 0x86, 0x50));
                }
                p.fill(cx - w / 2.0 - 6.0, y + 26.0, w + 12.0, 4.0, rgb(0xb8, 0xba, 0xc4));
                // A etiqueta no meio, entre a barra de metal e a borda de baixo.
                let lh = 54.0;
                let ly = if margin.is_some() { ((y + 30.0) + (y + bh - 13.0)) / 2.0 - lh / 2.0 } else { y + 44.0 };
                let lx = bx + 40.0;
                let lw = bw - 80.0;
                p.fill(lx, ly, lw, lh, rgb(0x4c, 0x4a, 0x50));
                p.fill(lx, ly, lw, 2.0, Color::RGBA(255, 255, 255, 50));
                let light = rgb(0xe0, 0xe0, 0xe6);
                let px = 30.0;
                p.text("SixteeN Pi", px, lx + 16.0, ly + (lh - px) / 2.0 - 2.0, light, Align::Left);
                let tag = 16.0;
                p.text("MODEL NO. SXP-016", tag, lx + lw - 16.0, ly + (lh - tag) / 2.0 - 1.0, light, Align::Right);
                p.fill(lx + 16.0, ly + lh - 9.0, lw - 32.0, 1.0, Color::RGBA(255, 255, 255, 90));
            }
        }
        // O fundo da boca e a moldura de trás (a da frente vem depois do
        // cartucho, em `slot_front`).
        p.fill(cx - w / 2.0 - 3.0, y - 3.0, w + 6.0, 26.0, lip);
        p.fill(cx - w / 2.0, y, w, 20.0, pal::SLOT());
    }

    /// A borda da frente da boca, por cima do cartucho que entra.
    fn slot_front(p: &mut Painter, console: Console, cx: f32, y: f32, w: f32) {
        let (_, _, lip, _) = Self::slot_colors(console);
        p.fill(cx - w / 2.0 - 3.0, y + SLOT_SINK, w + 6.0, 23.0 - SLOT_SINK, lip);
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

/// Onde começam as linhas de baixo do painel (FPS, temperatura, CPU e RAM),
/// em 720p: coladas no fim da tela, longe do console.
pub const PANEL_STATS_Y: f32 = 658.0;
/// Onde começa a logo do jogo, no alto da barra.
const PANEL_TOP: f32 = 24.0;
/// A altura máxima do console da barra (do topo do cartucho à base), em 720p.
const PANEL_CONSOLE_H: f32 = 222.0;
/// A borda esquerda útil da barra da direita.
pub const PANEL_X: f32 = 978.0;
/// A boca do slot do console da barra, em unidades do desenho (a escala
/// põe boca + margem na largura da barra).
const PANEL_MOUTH: f32 = 420.0;

/// A altura do corpo do console da barra, em unidades do desenho, para
/// todos ficarem da mesma altura na tela: a do NES (128 com margem 60, ≈ 76
/// px). Margem maior encolhe a escala, então o corpo cresce na mesma conta.
fn panel_body_h(margin: f32) -> f32 {
    128.0 * (PANEL_MOUTH + margin) / (PANEL_MOUTH + 60.0)
}
/// Onde acaba o console, logo acima das medidas: preso embaixo, ele não
/// muda de lugar de um jogo para o outro.
const PANEL_CONSOLE_END: f32 = 640.0;
/// A altura do título de um bloco da barra ("Sua história", "Controles").
const PANEL_HEAD_H: f32 = 27.0;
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
/// grande), o nome, ano e editora. Devolve onde ela termina.
fn draw_game_card(p: &mut Painter, media_root: &Path, console: Console, game: &Path) -> f32 {
    let (x, w) = (PANEL_X, PANEL_W);
    let cx = x + w / 2.0;
    let base = media_root.join(console.dir_name());
    let user = InfoTable::load(&base.join("infos"));
    let info = retroplay_domain::infodb::game_info(console, game, user.get(game)).unwrap_or_default();
    let title = retroplay_domain::library::display_title(game);

    let mut y = PANEL_TOP;
    let logo = logo_path(media_root, console, game);
    match p.game_logo(&logo, x, y, w, LOGO_H) {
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

    y
}

/// Um bloco da barra do jogo: o título no meio e as linhas "nome … valor".
fn draw_panel_block(p: &mut Painter, title: &str, rows: &[(&str, String)], y: f32, row_h: f32) {
    let (x, w) = (PANEL_X, PANEL_W);
    p.text(title, 17.0, x + w / 2.0, y, pal::LILAC(), Align::Center);
    for (i, (name, value)) in rows.iter().enumerate() {
        let y = y + PANEL_HEAD_H + i as f32 * row_h;
        p.text(name, 16.0, x + 4.0, y, pal::GREY(), Align::Left);
        p.text(value, 16.0, x + w - 4.0, y, pal::LIGHT(), Align::Right);
    }
}

/// Onde ficam a história e os controles entre o ano e o console.
#[derive(Debug, PartialEq)]
struct PanelFlow {
    row_h: f32,
    /// A linha "Nesta partida" cabe?
    live: bool,
    history_y: f32,
    line_y: f32,
    controls_y: f32,
}

impl PanelFlow {
    /// Folgas iguais em volta da história, da divisória e dos controles.
    /// Apertado (cartucho de NES, nome em duas linhas, modo Zaparoo), as
    /// linhas se juntam e, por último, sai a "Nesta partida".
    fn new(top: f32, bottom: f32, controls: usize) -> Self {
        let fit = |row_h: f32, live: bool| {
            let history = PANEL_HEAD_H + row_h * if live { 4.0 } else { 3.0 };
            let controls = PANEL_HEAD_H + row_h * controls as f32;
            (history, (bottom - top - history - controls) / 4.0)
        };
        let tries = [(25.0, true), (22.0, true), (22.0, false)];
        let (row_h, live) = tries.into_iter().find(|&(r, l)| fit(r, l).1 >= 6.0).unwrap_or(tries[2]);
        let (history, gap) = fit(row_h, live);
        let gap = gap.max(0.0);
        let line_y = top + gap + history + gap;
        PanelFlow { row_h, live, history_y: top + gap, line_y, controls_y: line_y + gap }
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
const LOGO_WORD_ASPECT: f32 = 1024.0 / 270.0;
/// Abaixo desta largura a logo perde a faixa "RETROCONSOLE SYSTEM".
const LOGO_SMALL_W: f32 = 200.0;

/// "4:3 + console": a barra da direita (x de 960 a 1280 em 720p) com o
/// console visto de frente e o cartucho do jogo encaixado, parado, como o
/// painel do SixteeN: um bloco largo e baixo (altura ~55% da largura), a
/// base de plástico em 40% dele com a borda escura embaixo, a boca preta do
/// slot com moldura no topo da base, o cartucho em pé ocupando o espaço
/// acima com 50% (SNES) ou 40% (NES, Mega Drive) para dentro, e a logo do
/// SixteeN Pi gravada na face da base.
/// Em cima dele, a história do jogo e os controles; embaixo, as medidas.
/// Desenhado uma vez por jogo, numa textura. Devolve a altura da linha
/// "Nesta partida", que muda a cada segundo e é desenhada por fora (`None`
/// se ela não coube).
pub fn draw_console_panel(
    p: &mut Painter,
    media_root: &Path,
    console: Console,
    game: &Path,
    zaparoo_mode: bool,
    history: &History,
) -> Option<f32> {
    let info_end = draw_game_card(p, media_root, console, game);
    let (gx, gw) = (PANEL_X, PANEL_W);
    let title = retroplay_domain::library::display_title(game);
    let art = media_art(media_root, console, game);

    // O console do slot (o mesmo desenho da tela de inserir), do tamanho do
    // cartucho: a boca quase do tamanho do corpo, e tudo na mesma escala.
    const MOUTH: f32 = PANEL_MOUTH;
    let aspect = match (&art, console) {
        (MediaArt::Photo(path), _) => photo_aspect(path),
        (_, Console::Snes) => LYING_CART,
        (_, Console::Nes) => (0.62, 0.69),
        _ => (0.78, 0.62),
    };
    let PanelFit { margin, k, body, depth, cart: (w, h) } = PanelFit::new(console, aspect);
    let mid = gx + gw / 2.0;
    let sink = SLOT_SINK * k;
    // `my` é o topo da boca.
    let my = (PANEL_CONSOLE_END - body).round();
    let console_top = my - h * (1.0 - depth);

    // A história e os controles, centrados entre o ano e o cartucho.
    let controls: Vec<(&str, String)> = if zaparoo_mode {
        vec![
            ("Tirar o cartão", "fechar o jogo".into()),
            ("Mesmo cartão", "voltar ao jogo".into()),
            ("R + SELECT (3 s)", "reiniciar".into()),
        ]
    } else {
        vec![("L + R + START + SELECT", "sair".into()), ("R + SELECT (3 s)", "reiniciar".into())]
    };
    let flow = PanelFlow::new(info_end, console_top, controls.len());
    let first = match (history.plays, history.first) {
        (0, _) => "hoje".into(),
        (_, Some(d)) => d.short(),
        (_, None) => "sem data".into(),
    };
    let beaten = match (history.beaten, history.beaten_on) {
        (false, _) => "ainda não".into(),
        (true, Some(d)) => d.short(),
        (true, None) => "sim".into(),
    };
    let mut rows = vec![("Primeira execução", first), ("Tempo de jogo", duration(history.seconds))];
    if flow.live {
        rows.push(("Nesta partida", String::new()));
    }
    rows.push(("Zerado", beaten));
    draw_panel_block(p, "Sua história", &rows, flow.history_y, flow.row_h);
    p.fill(gx, flow.line_y, gw, 1.0, pal::SEL());
    draw_panel_block(p, "Controles", &controls, flow.controls_y, flow.row_h);

    p.transform(Some((k, mid, my, mid, my)));
    Menu::console_slot(p, console, mid, my, MOUTH, Some(margin));
    p.transform(None);

    {
        let (cx, cy) = (mid - w / 2.0, my + depth * h - h);
        p.clip(Some((gx, console_top - 4.0, gw, my + sink - (console_top - 4.0))));
        match &art {
            MediaArt::Photo(path) => {
                p.image(path, cx, cy, w, h, 0.0);
            }
            MediaArt::Generic { label: cover } => Menu::generic_cart(p, console, cover.as_deref(), &title, cx, cy, w, h),
        }
        p.clip(None);
    }

    // A borda da frente da boca, por cima do cartucho.
    p.transform(Some((k, mid, my, mid, my)));
    Menu::slot_front(p, console, mid, my, MOUTH);
    p.transform(None);
    flow.live.then_some(flow.history_y + PANEL_HEAD_H + 2.0 * flow.row_h)
}

/// As medidas do console e do cartucho na barra do jogo, em 720p.
struct PanelFit {
    /// Quanto o corpo passa da boca, em unidades do desenho.
    margin: f32,
    /// Pixels por unidade do desenho.
    k: f32,
    /// A altura do corpo do console abaixo do topo da boca.
    body: f32,
    /// A parte do cartucho que afunda na boca.
    depth: f32,
    /// Largura e altura do cartucho.
    cart: (f32, f32),
}

impl PanelFit {
    /// `aspect`: largura e altura do cartucho, em qualquer unidade.
    fn new(console: Console, (aw, ah): (f32, f32)) -> Self {
        // Todos da mesma altura na tela (a do NES, ver `panel_body_h`). O SNES
        // com a boca quase da largura da barra, para o cartucho ficar maior.
        let margin = match console {
            Console::Nes => 60.0,
            Console::Snes => 16.0,
            Console::Genesis => 100.0,
            Console::Gb => 130.0,
        };
        let k = PANEL_W / (PANEL_MOUTH + margin);
        let body = (panel_body_h(margin) - 8.0) * k;
        // O cartucho: cabe na boca, e a parte de baixo afunda nela.
        let depth = if console == Console::Snes { 0.5 } else { 0.4 };
        let room = PANEL_CONSOLE_H - body - 2.0;
        let scale = ((PANEL_MOUTH * k - 8.0) / aw).min(room / (ah * (1.0 - depth)));
        PanelFit { margin, k, body, depth, cart: (aw * scale, ah * scale) }
    }
}

/// Quantas vezes o painel do jogo é maior que o desenho de 720p, para uma
/// saída de `out_h` linhas. Até 1080p: a GPU do Pi 3 não passa de 2048 px.
pub fn panel_scale(out_h: u32) -> f32 {
    (out_h as f32 / 720.0).clamp(1.0, 1.5)
}

/// A proporção das fotos de cartucho deitado.
const LYING_CART: (f32, f32) = (CARTRIDGE_BOX.0 as f32, CARTRIDGE_BOX.1 as f32);

/// A caixa da foto do cartucho: a do cartucho americano do NES (em pé) tem
/// a proporção da foto, senão ele fica miúdo dentro da caixa deitada.
fn photo_aspect(path: &Path) -> (f32, f32) {
    portrait_aspect(path).map_or(LYING_CART, |a| (a, 1.0))
}

/// Largura/altura de uma foto de cartucho em pé (mais alta que larga, como o
/// cartucho americano do NES); `None` nas deitadas. Só lê o cabeçalho.
fn portrait_aspect(path: &Path) -> Option<f32> {
    let (w, h) = crate::thumbs::dimensions(path)?;
    (h > 0 && (w as f32 / h as f32) < 1.2).then(|| w as f32 / h as f32)
}

#[cfg(test)]
mod tests {
    //! O caminho do menu sem tela nem controle: boot → console → lista →
    //! mídia entrando → jogo, com os botões chegando como no loop real.
    use super::*;
    use retroplay_domain::Game;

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

    #[test]
    fn start_opens_the_history_and_x_stamps_it() {
        let root = std::env::temp_dir().join(format!("retroplay-menu-history-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let day = |day| Date { year: 2026, month: 6, day };
        let mut m = Menu::new(sorted(lib(&[Console::Snes], 2)), &root, 0.0);
        m.history_dir = Some(root.clone());
        m.today = Some(day(21));
        let g = m.lib.consoles[0].1[0].path.clone();
        let file = history_path(&root, Console::Snes, &g);
        m.update(NONE, NONE, BOOT_S + 0.01);
        tap(&mut m, Joypad::START, 5.6);
        assert!(matches!(&m.screen, Screen::History { game, .. } if *game == g));
        tap(&mut m, Joypad::X, 5.7);
        assert_eq!(History::load(&file).unwrap().beaten_on, Some(day(21)));
        // Tirou sem querer: carimbar de novo devolve a data de antes.
        m.today = Some(day(30));
        tap(&mut m, Joypad::X, 5.8);
        assert!(!History::load(&file).unwrap().beaten);
        tap(&mut m, Joypad::X, 5.9);
        assert_eq!(History::load(&file).unwrap().beaten_on, Some(day(21)));
        tap(&mut m, Joypad::B, 6.0);
        assert_eq!(m.screen, Screen::Games);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn eject_says_how_long_and_then_moves_on() {
        let mut m = Menu::new(lib(&[Console::Snes], 1), Path::new("/nada"), 0.0);
        let g = m.lib.consoles[0].1[0].path.clone();
        m.eject(Console::Snes, g.clone(), 2520, Screen::Games, 10.0);
        assert!(matches!(&m.screen, Screen::Eject { lines, .. } if lines.0 == "Você jogou 42 min"));
        assert_eq!(m.sound_cue(10.5), Some((Sfx::Eject, 0.5)));
        m.update(NONE, NONE, 10.0 + EJECT_S + 0.01);
        assert_eq!(m.screen, Screen::Games);
        // Abriu e fechou: não diz nada, e B pula a animação.
        m.eject(Console::Snes, g, 5, Screen::Games, 20.0);
        assert!(matches!(&m.screen, Screen::Eject { lines, .. } if lines.0.is_empty()));
        tap(&mut m, Joypad::B, 20.1);
        assert_eq!(m.screen, Screen::Games);
    }

    #[test]
    fn panel_blocks_fit_between_the_year_and_the_console() {
        // SNES com folga; o pior caso (NES, nome em duas linhas, Zaparoo).
        for (top, bottom, controls) in [(163.0, 481.0, 2), (202.0, 420.0, 2), (202.0, 420.0, 3)] {
            let f = PanelFlow::new(top, bottom, controls);
            let rows = if f.live { 4.0 } else { 3.0 };
            assert!(f.history_y >= top + 6.0, "{f:?}");
            assert!(f.line_y >= f.history_y + PANEL_HEAD_H + rows * f.row_h, "{f:?}");
            assert!(f.controls_y + PANEL_HEAD_H + controls as f32 * f.row_h <= bottom, "{f:?}");
        }
        assert!(PanelFlow::new(163.0, 481.0, 2).live);
        assert!(!PanelFlow::new(202.0, 420.0, 3).live);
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
    fn x_flips_to_the_back_cover_and_moving_on_shows_the_front_again() {
        let root = std::env::temp_dir().join(format!("retroplay-menu-back-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mut m = Menu::new(sorted(lib(&[Console::Snes], 2)), &root, 0.0);
        let g = m.lib.consoles[0].1[0].path.clone();
        m.update(NONE, NONE, BOOT_S + 0.01);
        // Sem contracapa, X não faz nada.
        tap(&mut m, Joypad::X, 5.0);
        assert_eq!(m.back_shown, None);
        m.files.borrow_mut().clear();
        let dir = root.join("snes/backcover");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(format!("{}.png", g.file_stem().unwrap().to_str().unwrap())), b"").unwrap();
        tap(&mut m, Joypad::X, 5.1);
        assert_eq!(m.back_shown.as_ref(), Some(&g));
        tap(&mut m, Joypad::X, 5.2);
        assert_eq!(m.back_shown, None);
        tap(&mut m, Joypad::X, 5.3);
        tap(&mut m, Joypad::DOWN, 5.4);
        assert_eq!(m.back_shown, None);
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
        let mut m = Menu::new(lib(&[Console::Snes, Console::Genesis], 3), Path::new("/nada"), 0.0);
        assert_eq!(m.screen, Screen::Boot);
        m.update(NONE, NONE, BOOT_S - 0.1);
        assert_eq!(m.screen, Screen::Boot);
        m.update(NONE, NONE, BOOT_S + 0.01);
        assert_eq!(m.screen, Screen::Consoles);
        tap(&mut m, Joypad::RIGHT, 5.0);
        assert_eq!(m.lib.consoles[m.console].0, Tab::Console(Console::Genesis));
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
        let mut m = Menu::new(lib(&[Console::Snes, Console::Genesis], 5), Path::new("/nada"), 0.0);
        m.go(Screen::Consoles, 0.0);
        tap(&mut m, Joypad::RIGHT, 0.1);
        tap(&mut m, Joypad::A, 0.2);
        tap(&mut m, Joypad::DOWN, 0.3);
        tap(&mut m, Joypad::DOWN, 0.4);
        let expected = m.lib.consoles[1].1[2].path.clone();
        assert!(tap(&mut m, Joypad::A, 1.0).is_none());
        assert!(matches!(m.screen, Screen::Insert { console: Console::Genesis, .. }));
        // Durante a animação, apertar botão não pula nada.
        assert!(tap(&mut m, Joypad::A, 1.5).is_none());
        assert!(m.update(NONE, NONE, 1.0 + INSERT_S - 0.05).is_none());
        let act = m.update(NONE, NONE, 1.0 + INSERT_S + 0.01);
        match act {
            Some(Action::Launch { console, game }) => {
                assert_eq!(console, Console::Genesis);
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
        let mut m = Menu::new(lib(&[Console::Snes, Console::Genesis], 3), Path::new("/nada"), 0.0);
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
        tap(&mut m, Joypad::DOWN, 0.448);
        match tap(&mut m, Joypad::A, 0.449) {
            Some(Action::Config(c)) => assert!(!c.scanlines),
            _ => panic!("A nas scanlines deveria desligar"),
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
        // Reindexar abre a tela de progresso; a pasta chega e ela conta o
        // que mudou. B deixa o resto em segundo plano e vai para a lista.
        assert!(matches!(m.screen, Screen::Reindex));
        let mut fresh = m.lib.clone();
        fresh.consoles[0].1.pop();
        fresh.consoles[0].1.push(game(Console::Snes, "Zelda 99"));
        fresh.consoles[0].1.push(game(Console::Snes, "Zelda 98"));
        let total = fresh.total();
        m.reindexed(fresh);
        assert_eq!(m.reindex.found, Some((total, 2, 1)));
        tap(&mut m, Joypad::B, 0.801);
        assert!(matches!(m.screen, Screen::Games));
        // De volta às opções, na mesma linha.
        m.screen = Screen::Options { back: Box::new(Screen::Games) };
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
        let mut m = Menu::new(lib(&[Console::Snes, Console::Genesis], 3), Path::new("/nada"), 0.0);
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
        m.card_boot(Console::Genesis, game.clone(), 21.2);
        assert!(matches!(&m.screen, Screen::Insert { console: Console::Genesis, .. }));
        match m.update(NONE, NONE, 21.2 + INSERT_S + 0.01) {
            Some(Action::Launch { console, game: g }) => {
                assert_eq!(console, Console::Genesis);
                assert_eq!(g, game);
            }
            _ => panic!("o jogo deveria ligar"),
        }
        assert_eq!(m.screen, Screen::InsertCard { back: None });
    }

    #[test]
    fn card_outside_zaparoo_mode_and_unknown_card() {
        let mut m = Menu::new(lib(&[Console::Snes, Console::Genesis], 3), Path::new("/nada"), 0.0);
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
