//! As telas que existem tanto na lista quanto no menu de dentro do jogo
//! (screenshots e manual) e a dos estados, que só o jogo tem. Cada uma
//! guarda a própria seleção; quem a abriu decide o que fazer com o que ela
//! devolve.

use std::cell::Cell;
use std::path::Path;

use retroplay_domain::{Joypad, Slots};
use sdl3::pixels::Color;

use crate::menu::Menu;
use crate::paint::{pal, Align, Async, Painter, H, W};

/// A miniatura de um estado ou de um screenshot, e o screenshot aberto.
const SHOT: (f32, f32) = (256.0, 192.0);
const SHOT_BIG: (f32, f32) = (880.0, 660.0);
/// Os avisos que pedem confirmação.
const RED: Color = Color::RGB(0xF0, 0x70, 0x7A);

/// As setas que acabaram de ser apertadas, como passos (x, y).
fn arrows(pressed: Joypad) -> (isize, isize) {
    let on = |bit| pressed.held(bit) as isize;
    (on(Joypad::RIGHT) - on(Joypad::LEFT), on(Joypad::DOWN) - on(Joypad::UP))
}

fn turn(i: usize, d: isize, n: usize) -> usize {
    (i as isize + d).rem_euclid(n.max(1) as isize) as usize
}

/// A página do manual depois destes botões; `None`: voltar.
pub fn turn_page(pressed: Joypad, page: usize, pages: usize) -> Option<usize> {
    let any = |bits: &[u16]| bits.iter().any(|b| pressed.held(*b));
    if any(&[Joypad::B, Joypad::SELECT, Joypad::Y]) {
        None
    } else if any(&[Joypad::RIGHT, Joypad::R, Joypad::DOWN]) {
        Some((page + 1).min(pages.saturating_sub(1)))
    } else if any(&[Joypad::LEFT, Joypad::L, Joypad::UP]) {
        Some(page.saturating_sub(1))
    } else {
        Some(page)
    }
}

/// O que a tela pede a quem a abriu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Out {
    Back,
    /// Tirar um screenshot (ou salvar o estado) neste espaço.
    Write(usize),
    /// Carregar este estado.
    Load(usize),
}

/// A segunda vez que o botão é apertado confirma.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sure {
    Erase,
    Replace,
}

fn background(p: &mut Painter) {
    p.grad(0.0, 0.0, W, H, pal::BG_TOP(), pal::BG_BOTTOM());
}

/// Um cartão das grades de estados e de screenshots.
#[allow(clippy::too_many_arguments)]
fn card(p: &mut Painter, on: bool, x: f32, y: f32, image: Option<&Path>, empty: &str, label: &str, c: Color) {
    if on {
        p.fill(x, y, 276.0, 248.0, pal::SEL());
        p.fill(x, y + 244.0, 276.0, 4.0, pal::PURPLE());
    }
    let (ix, iy) = (x + 10.0, y + 10.0);
    match image {
        Some(i) => shot(p, i, ix, iy, SHOT),
        None => {
            p.fill(ix, iy, SHOT.0, SHOT.1, pal::INK());
            p.mid(empty, 20.0, ix + SHOT.0 / 2.0, iy + SHOT.1 / 2.0, pal::GREY(), Align::Center);
        }
    }
    p.text(label, 18.0, x + 138.0, y + 211.0, c, Align::Center);
}

/// Um screenshot numa caixa: aberto sem travar a tela.
fn shot(p: &mut Painter, image: &Path, x: f32, y: f32, (w, h): (f32, f32)) {
    p.fill(x, y, w, h, pal::SLOT());
    if let Async::Missing = p.image_async(image, x, y, w, h) {
        p.mid("sem imagem", 16.0, x + w / 2.0, y + h / 2.0, pal::DARK(), Align::Center);
    }
}

/// Os 8 screenshots de um jogo. `live`: aberta com o jogo rodando, dá para
/// tirar e substituir.
#[derive(Debug, Clone, PartialEq)]
pub struct Shots {
    slots: Slots,
    title: String,
    live: bool,
    list: Vec<Option<String>>,
    sel: usize,
    open: bool,
    sure: Option<Sure>,
    /// Um espaço cuja imagem mudou: as texturas dela saem do cache no
    /// próximo desenho.
    stale: Cell<bool>,
}

impl Shots {
    pub fn new(slots: Slots, title: &str, live: bool) -> Shots {
        let list = slots.list();
        // No jogo, no primeiro vazio; na lista, no primeiro que existe.
        let sel = list.iter().position(|s| s.is_some() != live).unwrap_or(0);
        Shots { slots, title: title.into(), live, list, sel, open: false, sure: None, stale: Cell::new(false) }
    }

    /// Um screenshot foi gravado ou apagado.
    pub fn refresh(&mut self) {
        self.list = self.slots.list();
        self.stale.set(true);
    }

    pub fn update(&mut self, pressed: Joypad) -> Option<Out> {
        let (dx, dy) = arrows(pressed);
        let full = self.list[self.sel].is_some();
        let sure = self.sure.take();
        if dx != 0 || dy != 0 {
            let n = self.list.len();
            if self.open {
                // Aberto, anda só pelos que existem (este existe).
                loop {
                    self.sel = turn(self.sel, if dx != 0 { dx } else { dy }, n);
                    if self.list[self.sel].is_some() {
                        break;
                    }
                }
            } else {
                self.sel = turn(self.sel, dx + 4 * dy, n);
            }
        } else if pressed.held(Joypad::B) {
            if !self.open {
                return Some(Out::Back);
            }
            self.open = false;
        } else if pressed.held(Joypad::Y) && full {
            if sure != Some(Sure::Erase) {
                self.sure = Some(Sure::Erase);
                return None;
            }
            if let Err(e) = self.slots.erase(self.sel) {
                log::warn!("screenshot {}: {e}", self.sel + 1);
            }
            self.open = false;
            self.refresh();
        } else if pressed.held(Joypad::X) && self.live && full && !self.open {
            if sure != Some(Sure::Replace) {
                self.sure = Some(Sure::Replace);
                return None;
            }
            return Some(Out::Write(self.sel));
        } else if pressed.held(Joypad::A) && !self.open {
            if full {
                self.open = true;
            } else if self.live {
                return Some(Out::Write(self.sel));
            }
        } else {
            self.sure = sure.filter(|_| pressed.0 == 0);
        }
        None
    }

    pub fn draw(&self, p: &mut Painter) {
        if self.stale.take() {
            p.assets.evict_images(self.slots.dir(), &[]);
        }
        let warning = match self.sure {
            Some(Sure::Erase) => "Aperte Y de novo para apagar este screenshot.",
            Some(Sure::Replace) => "Aperte X de novo para substituir pelo momento atual do jogo.",
            None => "",
        };
        let btn = pal::PURPLE();
        let here = &self.list[self.sel];
        if let (true, Some(when)) = (self.open, here) {
            p.fill(0.0, 0.0, W, H, Color::RGB(0, 0, 0));
            shot(p, &self.slots.image(self.sel), 200.0, 0.0, SHOT_BIG);
            Menu::hint(p, &[("Y", "apagar", btn), ("B", "voltar", btn)], 200.0, 676.0);
            let line = format!("{when} · espaço {} de {}", self.sel + 1, self.list.len());
            let (text, c) = if warning.is_empty() { (line.as_str(), pal::GREY()) } else { (warning, RED) };
            p.text(text, 18.0, W - 200.0, 678.0, c, Align::Right);
            return;
        }
        background(p);
        let w = p.text("Screenshots", 30.0, 78.0, 28.0, pal::LIGHT(), Align::Left);
        p.text_fit(&self.title, 20.0, 78.0 + w + 14.0, 38.0, 560.0, pal::GREY(), Align::Left);
        let n = self.list.iter().flatten().count();
        p.text(&format!("{n} de {} · na rede, em screenshots/", self.list.len()), 18.0, W - 78.0, 36.0, pal::GREY(), Align::Right);
        for (i, slot) in self.list.iter().enumerate() {
            let (x, y) = (68.0 + (i % 4) as f32 * 290.0, 82.0 + (i / 4) as f32 * 262.0);
            let image = self.slots.image(i);
            let (label, c) = match slot {
                Some(when) => (when.clone(), pal::LIGHT()),
                None if self.live => ("Tirar aqui".into(), pal::LILAC()),
                None => (format!("Espaço {}", i + 1), pal::GREY()),
            };
            let empty = if self.live { "+" } else { "vazio" };
            card(p, i == self.sel, x, y, slot.as_ref().map(|_| image.as_path()), empty, &label, c);
        }
        if !warning.is_empty() {
            p.text(warning, 19.0, 78.0, 614.0, RED, Align::Left);
        } else if !self.live && n == 0 {
            p.text("Para tirar um, abra as opções durante o jogo (L2 + R2 + SELECT) e escolha Screenshots.", 19.0, 78.0, 614.0, pal::GREY(), Align::Left);
        }
        let mut h = Vec::new();
        if here.is_some() {
            h.push(("A", "abrir", btn));
            if self.live {
                h.push(("X", "substituir", btn));
            }
            h.push(("Y", "apagar", btn));
        } else if self.live {
            h.push(("A", "tirar screenshot", btn));
        }
        h.push(("B", "voltar", btn));
        Menu::hint(p, &h, 78.0, 660.0);
    }
}

/// Os 4 estados de um jogo, para salvar ou para carregar.
#[derive(Debug, Clone, PartialEq)]
pub struct States {
    slots: Slots,
    title: String,
    save: bool,
    list: Vec<Option<String>>,
    sel: usize,
    sure: Option<Sure>,
}

impl States {
    pub fn new(slots: Slots, title: &str, save: bool) -> States {
        let list = slots.list();
        let sel = list.iter().position(|s| s.is_some() != save).unwrap_or(0);
        States { slots, title: title.into(), save, list, sel, sure: None }
    }

    pub fn update(&mut self, pressed: Joypad) -> Option<Out> {
        let (dx, dy) = arrows(pressed);
        let full = self.list[self.sel].is_some();
        let sure = self.sure.take();
        if dx + dy != 0 {
            self.sel = turn(self.sel, dx + dy, self.list.len());
        } else if pressed.held(Joypad::B) {
            return Some(Out::Back);
        } else if pressed.held(Joypad::Y) && full {
            if sure != Some(Sure::Erase) {
                self.sure = Some(Sure::Erase);
                return None;
            }
            if let Err(e) = self.slots.erase(self.sel) {
                log::warn!("estado {}: {e}", self.sel + 1);
            }
            self.list = self.slots.list();
        } else if pressed.held(Joypad::A) {
            if !self.save {
                return full.then_some(Out::Load(self.sel));
            }
            if full && sure != Some(Sure::Replace) {
                self.sure = Some(Sure::Replace);
                return None;
            }
            return Some(Out::Write(self.sel));
        } else {
            self.sure = sure.filter(|_| pressed.0 == 0);
        }
        None
    }

    pub fn draw(&self, p: &mut Painter) {
        background(p);
        let title = if self.save { "Salvar estado" } else { "Carregar estado" };
        p.text(title, 34.0, W / 2.0, 80.0, pal::LIGHT(), Align::Center);
        p.text_fit(&format!("{} · o jogo está em pausa", self.title), 20.0, W / 2.0, 130.0, 1100.0, pal::GREY(), Align::Center);
        for (i, slot) in self.list.iter().enumerate() {
            let image = self.slots.image(i);
            let empty = format!("Espaço {}", i + 1);
            let (label, c) = slot.as_deref().map_or((empty.as_str(), pal::GREY()), |w| (w, pal::LIGHT()));
            let x = 68.0 + i as f32 * 290.0;
            card(p, i == self.sel, x, 206.0, slot.as_ref().map(|_| image.as_path()), "vazio", label, c);
        }
        let full = self.list[self.sel].is_some();
        let msg = match (self.sure, self.save, full) {
            (Some(Sure::Erase), ..) => "Aperte Y de novo para apagar este estado.",
            (Some(Sure::Replace), ..) => "Este espaço já tem um estado. Aperte A de novo para substituir pelo atual.",
            (None, true, _) => "O save do jogo continua funcionando igual. O estado é uma cópia do momento exato.",
            (None, false, true) => "O jogo volta para este momento. O que veio depois se perde, se você não salvou.",
            (None, false, false) => "Este espaço está vazio.",
        };
        p.text(msg, 20.0, W / 2.0, 500.0, if self.sure.is_some() { RED } else { pal::GREY() }, Align::Center);
        let btn = pal::PURPLE();
        let mut h = Vec::new();
        if self.save || full {
            h.push(("A", if !self.save { "carregar" } else if full { "substituir" } else { "salvar aqui" }, btn));
        }
        if full {
            h.push(("Y", "apagar", btn));
        }
        h.push(("B", "voltar", btn));
        Menu::hint(p, &h, 78.0, 620.0);
        let dir = self.slots.dir().file_name().and_then(|n| n.to_str()).unwrap_or("");
        p.text_fit(&format!("states/{dir}"), 18.0, W - 78.0, 624.0, 560.0, pal::GREY(), Align::Right);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    const NONE: Joypad = Joypad(0);
    fn b(bit: u16) -> Joypad {
        Joypad(bit)
    }

    fn root(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("retroplay-views-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn shots_need_a_second_press_to_replace_or_erase() {
        let dir = root("shots");
        let slots = Slots::shots(&dir, Path::new("/r/J.sfc"));
        slots.write(0, "hoje", b"x", None).unwrap();
        let mut v = Shots::new(slots.clone(), "J", true);
        assert_eq!(v.sel, 1, "abre no primeiro vazio");
        assert_eq!(v.update(b(Joypad::A)), Some(Out::Write(1)));
        v.update(b(Joypad::LEFT));
        assert_eq!(v.update(b(Joypad::X)), None);
        assert_eq!(v.update(NONE), None);
        assert_eq!(v.update(b(Joypad::X)), Some(Out::Write(0)));
        // Andar cancela a pergunta.
        v.update(b(Joypad::Y));
        v.update(b(Joypad::RIGHT));
        v.update(b(Joypad::LEFT));
        v.update(b(Joypad::Y));
        assert!(slots.list()[0].is_some());
        v.update(b(Joypad::Y));
        assert!(slots.list()[0].is_none());

        // Da lista: só ver.
        let mut v = Shots::new(slots, "J", false);
        assert_eq!(v.update(b(Joypad::A)), None);
        assert_eq!(v.update(b(Joypad::X)), None);
        assert_eq!(v.update(b(Joypad::B)), Some(Out::Back));
    }

    #[test]
    fn an_open_shot_walks_only_over_the_ones_that_exist() {
        let dir = root("open");
        let slots = Slots::shots(&dir, Path::new("/r/J.sfc"));
        for i in [1, 6] {
            slots.write(i, "hoje", b"x", None).unwrap();
        }
        let mut v = Shots::new(slots, "J", false);
        v.update(b(Joypad::A));
        assert_eq!((v.sel, v.open), (1, true));
        v.update(b(Joypad::RIGHT));
        assert_eq!(v.sel, 6);
        v.update(b(Joypad::DOWN));
        assert_eq!(v.sel, 1);
        assert_eq!(v.update(b(Joypad::B)), None);
        assert_eq!(v.update(b(Joypad::B)), Some(Out::Back));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn states_load_only_what_exists_and_confirm_overwrites() {
        let dir = root("states");
        let slots = Slots::states(&dir, Path::new("/r/J.sfc"));
        let mut load = States::new(slots.clone(), "J", false);
        assert_eq!(load.update(b(Joypad::A)), None);
        slots.write(2, "hoje", b"x", Some(b"s")).unwrap();
        let mut load = States::new(slots.clone(), "J", false);
        assert_eq!(load.update(b(Joypad::A)), Some(Out::Load(2)));
        let mut save = States::new(slots.clone(), "J", true);
        assert_eq!(save.update(b(Joypad::A)), Some(Out::Write(0)));
        save.update(b(Joypad::RIGHT));
        save.update(b(Joypad::RIGHT));
        assert_eq!(save.update(b(Joypad::A)), None);
        assert_eq!(save.update(b(Joypad::A)), Some(Out::Write(2)));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn manual_pages_stop_at_the_ends() {
        assert_eq!(turn_page(b(Joypad::RIGHT), 1, 2), Some(1));
        assert_eq!(turn_page(b(Joypad::L), 0, 2), Some(0));
        assert_eq!(turn_page(NONE, 1, 2), Some(1));
        assert_eq!(turn_page(b(Joypad::B), 1, 2), None);
    }
}
