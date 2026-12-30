//! Controles plug and play: todo gamepad que o SDL vê vira uma porta, na
//! ordem em que conectou. O teclado é reserva na porta 0.

use sdl3::gamepad::{Axis, Button as PadBtn, Gamepad};
use sdl3::keyboard::{KeyboardState, Scancode};
use sdl3::joystick::JoystickId;
use sdl3::GamepadSubsystem;
use retroplay_domain::Joypad;
use retroplay_emulation::Button;

pub const MAX_PADS: usize = 2;
const STICK_DEADZONE: i16 = 16_000;
/// O quanto o gatilho (L2/R2, um eixo no SDL) desce para valer como botão.
const TRIGGER_ON: i16 = 12_000;

/// Posições do controle SDL (Xbox/PlayStation/8BitDo) para o joypad do
/// libretro, pela posição física: o de baixo é o B do SNES, o da direita é o A.
const PAD_MAP: [(PadBtn, u16); 12] = [
    (PadBtn::South, Joypad::B),
    (PadBtn::East, Joypad::A),
    (PadBtn::West, Joypad::Y),
    (PadBtn::North, Joypad::X),
    (PadBtn::Back, Joypad::SELECT),
    (PadBtn::Start, Joypad::START),
    (PadBtn::LeftShoulder, Joypad::L),
    (PadBtn::RightShoulder, Joypad::R),
    (PadBtn::DPadUp, Joypad::UP),
    (PadBtn::DPadDown, Joypad::DOWN),
    (PadBtn::DPadLeft, Joypad::LEFT),
    (PadBtn::DPadRight, Joypad::RIGHT),
];

const KEY_MAP: [(Scancode, u16); 14] = [
    (Scancode::Z, Joypad::B),
    (Scancode::X, Joypad::A),
    (Scancode::A, Joypad::Y),
    (Scancode::S, Joypad::X),
    (Scancode::RShift, Joypad::SELECT),
    (Scancode::Return, Joypad::START),
    (Scancode::Q, Joypad::L),
    (Scancode::W, Joypad::R),
    (Scancode::_1, Joypad::L2),
    (Scancode::_2, Joypad::R2),
    (Scancode::Up, Joypad::UP),
    (Scancode::Down, Joypad::DOWN),
    (Scancode::Left, Joypad::LEFT),
    (Scancode::Right, Joypad::RIGHT),
];

/// Os bits do `Joypad` que vão para o core. L2 e R2 ficam de fora: o
/// controle do SNES não os tem, e o snes9x usaria para outra coisa.
pub const BUTTON_BITS: [(u16, Button); 12] = [
    (Joypad::B, Button::B),
    (Joypad::Y, Button::Y),
    (Joypad::SELECT, Button::Select),
    (Joypad::START, Button::Start),
    (Joypad::UP, Button::Up),
    (Joypad::DOWN, Button::Down),
    (Joypad::LEFT, Button::Left),
    (Joypad::RIGHT, Button::Right),
    (Joypad::A, Button::A),
    (Joypad::X, Button::X),
    (Joypad::L, Button::L),
    (Joypad::R, Button::R),
];

#[derive(Default)]
pub struct Pads {
    open: Vec<(JoystickId, Gamepad)>,
}

impl Pads {
    /// Reabre a lista quando um controle entra ou sai, mantendo os que já
    /// estavam abertos (abrir de novo custa dezenas de ms).
    pub fn sync(&mut self, sys: &GamepadSubsystem) {
        let Ok(ids) = sys.gamepads() else {
            return;
        };
        let mut old = std::mem::take(&mut self.open);
        for id in ids.into_iter().take(MAX_PADS) {
            if let Some(pos) = old.iter().position(|(pid, _)| *pid == id) {
                self.open.push(old.swap_remove(pos));
            } else if let Ok(pad) = sys.open(id) {
                log::info!("controle {}: {}", self.open.len() + 1, pad.name().unwrap_or_default());
                self.open.push((id, pad));
            }
        }
    }

    pub fn count(&self) -> usize {
        self.open.len()
    }

    /// O estado de cada porta. Porta 0 soma o teclado.
    pub fn read(&self, kb: &KeyboardState) -> [Joypad; MAX_PADS] {
        let mut out = [Joypad::default(); MAX_PADS];
        for (port, (_, pad)) in self.open.iter().enumerate() {
            out[port].0 |= pad_bits(pad);
        }
        for (sc, bit) in KEY_MAP {
            if kb.is_scancode_pressed(sc) {
                out[0].0 |= bit;
            }
        }
        out
    }
}

fn pad_bits(pad: &Gamepad) -> u16 {
    let mut bits = 0;
    for (btn, bit) in PAD_MAP {
        if pad.button(btn) {
            bits |= bit;
        }
    }
    for (axis, bit) in [(Axis::TriggerLeft, Joypad::L2), (Axis::TriggerRight, Joypad::R2)] {
        if pad.axis(axis) > TRIGGER_ON {
            bits |= bit;
        }
    }
    // Analógico esquerdo também anda, para controles sem d-pad bom.
    let (x, y) = (pad.axis(Axis::LeftX), pad.axis(Axis::LeftY));
    if x < -STICK_DEADZONE {
        bits |= Joypad::LEFT;
    }
    if x > STICK_DEADZONE {
        bits |= Joypad::RIGHT;
    }
    if y < -STICK_DEADZONE {
        bits |= Joypad::UP;
    }
    if y > STICK_DEADZONE {
        bits |= Joypad::DOWN;
    }
    bits
}
