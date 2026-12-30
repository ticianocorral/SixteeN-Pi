//! O que abre por cima do jogo em pausa: a pergunta de sair, as opções
//! (L2 + R2 + SELECT) e as telas delas, e o aviso de cartão tirado. Só
//! decide e desenha; quem mexe no jogo é o `player`.

use std::path::PathBuf;

use retroplay_domain::{Joypad, Slots};
use sdl3::pixels::Color;

use crate::menu::Menu;
use crate::paint::{pal, Align, Painter, H, W};
use crate::views::{turn_page, Out, Shots, States};

/// O que o jogo em pausa deve fazer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Stay,
    Resume,
    /// Fecha o jogo (confirmado).
    Exit,
    SaveState(usize),
    LoadState(usize),
    TakeShot(usize),
}

/// O que o menu precisa saber do jogo.
pub struct About {
    pub title: String,
    pub states: Slots,
    pub shots: Slots,
    /// As páginas do manual, se o jogo tem um.
    pub manual: Option<Vec<PathBuf>>,
}

#[derive(Debug, Clone, PartialEq)]
enum View {
    /// "Sair do jogo?", com o botão escolhido.
    Exit(usize),
    Menu,
    States(States),
    Shots(Shots),
    /// A página aberta do manual.
    Manual(usize),
    /// O cartão NFC saiu do leitor: a resposta vem do leitor ou do A.
    CardOut,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Item {
    Resume,
    Save,
    Load,
    Shots,
    Manual,
    Exit,
}

pub struct GameMenu {
    view: View,
    /// A linha do menu de opções.
    row: usize,
}

const EXIT_BUTTONS: [&str; 3] = ["Continuar", "Opções", "Sair"];
const NONE: &str = "não tem";

impl GameMenu {
    fn at(view: View) -> GameMenu {
        GameMenu { view, row: 0 }
    }

    pub fn exit() -> GameMenu {
        Self::at(View::Exit(0))
    }

    pub fn options() -> GameMenu {
        Self::at(View::Menu)
    }

    pub fn card_out() -> GameMenu {
        Self::at(View::CardOut)
    }

    pub fn is_card_out(&self) -> bool {
        self.view == View::CardOut
    }

    /// O screenshot pedido foi gravado.
    pub fn shot_taken(&mut self) {
        if let View::Shots(s) = &mut self.view {
            s.refresh();
        }
    }

    fn items(a: &About) -> [(Item, &'static str, String); 6] {
        let count = |s: &Slots| s.list().iter().flatten().count();
        let states = count(&a.states);
        [
            (Item::Resume, "Continuar", String::new()),
            (Item::Save, "Salvar estado", String::new()),
            (Item::Load, "Carregar estado", if states > 0 { format!("{states} de 4") } else { "nenhum".into() }),
            (Item::Shots, "Screenshots", format!("{} de 8", count(&a.shots))),
            (Item::Manual, "Ver manual", if a.manual.is_some() { String::new() } else { NONE.into() }),
            (Item::Exit, "Sair do jogo", String::new()),
        ]
    }

    pub fn update(&mut self, a: &About, pressed: Joypad) -> Act {
        let on = |bit| pressed.held(bit);
        let side = on(Joypad::RIGHT) as isize - on(Joypad::LEFT) as isize;
        let down = on(Joypad::DOWN) as isize - on(Joypad::UP) as isize;
        let out = match &mut self.view {
            View::CardOut => return Act::Stay,
            View::Exit(sel) => {
                // Não dá a volta: segurar para um lado para no botão da ponta.
                *sel = sel.saturating_add_signed(side).min(EXIT_BUTTONS.len() - 1);
                let sel = *sel;
                if on(Joypad::B) {
                    return Act::Resume;
                }
                if !on(Joypad::A) {
                    return Act::Stay;
                }
                match sel {
                    0 => return Act::Resume,
                    1 => self.view = View::Menu,
                    _ => return Act::Exit,
                }
                return Act::Stay;
            }
            View::Menu => {
                self.row = (self.row as isize + down).rem_euclid(6) as usize;
                if on(Joypad::B) {
                    return Act::Resume;
                }
                if !on(Joypad::A) {
                    return Act::Stay;
                }
                match Self::items(a)[self.row].0 {
                    Item::Resume => return Act::Resume,
                    Item::Exit => return Act::Exit,
                    Item::Save => self.view = View::States(States::new(a.states.clone(), &a.title, true)),
                    Item::Load => self.view = View::States(States::new(a.states.clone(), &a.title, false)),
                    Item::Shots => self.view = View::Shots(Shots::new(a.shots.clone(), &a.title, true)),
                    Item::Manual if a.manual.is_some() => self.view = View::Manual(0),
                    Item::Manual => {}
                }
                return Act::Stay;
            }
            View::States(s) => match s.update(pressed) {
                Some(Out::Write(i)) => return Act::SaveState(i),
                Some(Out::Load(i)) => return Act::LoadState(i),
                out => out,
            },
            View::Shots(s) => match s.update(pressed) {
                Some(Out::Write(i)) => return Act::TakeShot(i),
                out => out,
            },
            View::Manual(page) => match turn_page(pressed, *page, a.manual.as_ref().map_or(0, Vec::len)) {
                Some(to) => {
                    *page = to;
                    None
                }
                None => Some(Out::Back),
            },
        };
        // B numa das telas: volta para o menu.
        if out == Some(Out::Back) {
            self.view = View::Menu;
        }
        Act::Stay
    }

    pub fn draw(&self, p: &mut Painter, a: &About) {
        match &self.view {
            View::Exit(sel) => {
                ask(p, "Sair do jogo?", "O progresso salvo no jogo fica guardado.", &EXIT_BUTTONS, *sel, "direcional escolhe   ·   A confirma   ·   B continua");
            }
            View::CardOut => {
                ask(p, "Deseja fechar o jogo?", "Para continuar, reinsira o cartão.", &["Fechar o jogo"], 0, "A fecha   ·   o cartão de volta continua");
            }
            View::Menu => self.draw_menu(p, a),
            View::States(s) => s.draw(p),
            View::Shots(s) => s.draw(p),
            View::Manual(page) => Menu::draw_manual(p, &a.title, a.manual.as_deref().unwrap_or_default(), *page),
        }
    }

    fn draw_menu(&self, p: &mut Painter, a: &About) {
        let items = Self::items(a);
        p.fill(0.0, 0.0, W, H, Color::RGBA(0, 0, 0, 153));
        let h = items.len() as f32 * 52.0 + 78.0;
        let (x, y, w) = (220.0, H / 2.0 - h / 2.0, 520.0);
        p.fill(x - 2.0, y - 2.0, w + 4.0, h + 4.0, pal::DARK());
        p.fill(x, y, w, h, pal::INK());
        p.fill(x, y, w, 4.0, pal::PURPLE());
        p.text("Opções", 26.0, x + 28.0, y + 18.0, pal::WHITE(), Align::Left);
        for (i, (_, name, value)) in items.iter().enumerate() {
            let top = y + 62.0 + i as f32 * 52.0;
            if i == self.row {
                p.fill(x, top, w, 48.0, pal::SEL());
                p.fill(x, top, 4.0, 48.0, pal::PURPLE());
            }
            let off = value == NONE;
            p.mid(name, 23.0, x + 28.0, top + 24.0, if off { pal::DARK() } else { pal::LIGHT() }, Align::Left);
            p.mid(value, 18.0, x + w - 24.0, top + 24.0, if off { pal::DARK() } else { pal::GREY() }, Align::Right);
        }
        let btn = pal::PURPLE();
        Menu::hint(p, &[("A", "escolher", btn), ("B", "continuar", btn)], x, y + h + 14.0);
    }
}

/// Pastilha (retângulo com pontas redondas) com o texto no meio.
fn pill(p: &mut Painter, x: f32, y: f32, w: f32, h: f32, fill: Color, text: &str) {
    let r = h / 2.0;
    p.fill(x + r, y, w - h, h, fill);
    p.circle(x + r, y + r, r, fill);
    p.circle(x + w - r, y + r, r, fill);
    p.mid(text, 22.0, x + w / 2.0, y + r, pal::WHITE(), Align::Center);
}

/// A caixa de pergunta no meio da tela, com o fundo escurecido.
fn ask(p: &mut Painter, title: &str, sub: &str, buttons: &[&str], sel: usize, foot: &str) {
    p.fill(0.0, 0.0, W, H, Color::RGBA(0, 0, 0, 140));
    let (bw, bh) = (560.0, 250.0);
    let (bx, by) = ((W - bw) / 2.0, (H - bh) / 2.0);
    p.fill(bx - 2.0, by - 2.0, bw + 4.0, bh + 4.0, pal::DARK());
    p.fill(bx, by, bw, bh, pal::INK());
    p.fill(bx, by, bw, 4.0, pal::PURPLE());
    p.text(title, 34.0, W / 2.0, by + 36.0, pal::WHITE(), Align::Center);
    p.text(sub, 20.0, W / 2.0, by + 88.0, pal::GREY(), Align::Center);
    let (w, gap) = (if buttons.len() > 1 { 164.0 } else { 260.0 }, 12.0);
    let x0 = W / 2.0 - (buttons.len() as f32 * (w + gap) - gap) / 2.0;
    for (i, b) in buttons.iter().enumerate() {
        pill(p, x0 + i as f32 * (w + gap), by + 140.0, w, 54.0, if i == sel { pal::PURPLE() } else { pal::SEL() }, b);
    }
    p.text(foot, 16.0, W / 2.0, by + bh - 34.0, pal::DARK(), Align::Center);
}

/// Um aviso curto no alto da tela, por cima do jogo rodando (ex. "Jogo
/// reiniciado"), na mesma pastilha das caixas.
pub fn draw_toast(p: &mut Painter, text: &str) {
    let w = p.assets.measure(text, 22.0) + 64.0;
    pill(p, (W - w) / 2.0, 36.0, w, 50.0, pal::INK(), text);
    p.fill((W - w) / 2.0 + 25.0, 36.0, w - 50.0, 3.0, pal::PURPLE());
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn about(manual: Option<usize>) -> About {
        let (nowhere, game) = (Path::new("/nada"), Path::new("/r/J.sfc"));
        About {
            title: "J".into(),
            states: Slots::states(nowhere, game),
            shots: Slots::shots(nowhere, game),
            manual: manual.map(|n| (0..n).map(|i| format!("/m/{i}.jpg").into()).collect()),
        }
    }

    fn press(m: &mut GameMenu, a: &About, bits: &[u16]) -> Act {
        bits.iter().map(|b| m.update(a, Joypad(*b))).last().unwrap()
    }

    #[test]
    fn exit_starts_on_continue_and_reaches_the_options() {
        let a = about(None);
        assert_eq!(press(&mut GameMenu::exit(), &a, &[Joypad::A]), Act::Resume);
        assert_eq!(press(&mut GameMenu::exit(), &a, &[Joypad::RIGHT, Joypad::B]), Act::Resume);
        let right = Joypad::RIGHT;
        assert_eq!(press(&mut GameMenu::exit(), &a, &[right, right, right, Joypad::A]), Act::Exit);
        let mut m = GameMenu::exit();
        assert_eq!(press(&mut m, &a, &[right, Joypad::A]), Act::Stay);
        assert_eq!(m.view, View::Menu);
    }

    #[test]
    fn screens_go_back_to_the_menu_and_the_menu_to_the_game() {
        let a = about(Some(3));
        let mut m = GameMenu::options();
        for (row, opens_states) in [(1, true), (2, true), (3, false), (4, false)] {
            m.row = row;
            press(&mut m, &a, &[Joypad::A]);
            assert_ne!(m.view, View::Menu, "linha {row}");
            assert_eq!(matches!(m.view, View::States(_)), opens_states);
            assert_eq!(press(&mut m, &a, &[Joypad::B]), Act::Stay);
            assert_eq!(m.view, View::Menu);
        }
        assert_eq!(press(&mut m, &a, &[Joypad::B]), Act::Resume);
        // Cima, do topo, dá a volta até "Sair do jogo".
        assert_eq!(press(&mut GameMenu::options(), &a, &[Joypad::UP, Joypad::A]), Act::Exit);
    }

    #[test]
    fn saving_and_shooting_ask_the_player_and_no_manual_does_nothing() {
        let a = about(None);
        let mut m = GameMenu::options();
        assert_eq!(press(&mut m, &a, &[Joypad::DOWN, Joypad::A, Joypad::A]), Act::SaveState(0));
        let mut m = GameMenu::options();
        m.row = 3;
        assert_eq!(press(&mut m, &a, &[Joypad::A, Joypad::A]), Act::TakeShot(0));
        let mut m = GameMenu::options();
        m.row = 4;
        assert_eq!(press(&mut m, &a, &[Joypad::A]), Act::Stay);
        assert_eq!(m.view, View::Menu);
        // A pergunta do cartão só responde pelo leitor ou pelo `player`.
        assert_eq!(press(&mut GameMenu::card_out(), &a, &[Joypad::A]), Act::Stay);
    }
}
