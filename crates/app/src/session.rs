//! O SDL aberto uma vez para o sistema inteiro: janela (ou o KMS no Pi),
//! renderer, eventos, controles e áudio. Menu e jogo usam a mesma sessão.

use anyhow::{anyhow, Result};
use sdl3::event::Event;
use sdl3::keyboard::Keycode;
use sdl3::render::WindowCanvas;
use sdl3::{AudioSubsystem, EventPump, GamepadSubsystem, Sdl};
use retroplay_domain::{Config, Joypad};

use crate::pad::{Pads, MAX_PADS};

pub struct Session {
    _sdl: Sdl,
    pub canvas: WindowCanvas,
    pub events: EventPump,
    pub pad_sys: GamepadSubsystem,
    pub audio_sys: AudioSubsystem,
    pub pads: Pads,
    pub cfg: Config,
    prev: [Joypad; MAX_PADS],
}

/// O que aconteceu desde o último quadro.
#[derive(Default)]
pub struct Poll {
    pub quit: bool,
}

impl Session {
    pub fn new(cfg: Config, fullscreen: bool, headless: bool) -> Result<Self> {
        let sdl = sdl3::init().map_err(|e| anyhow!("SDL: {e}"))?;
        // Renderer de hardware na ordem provada dos apps. No Pi o build do
        // SDL3 só tem kmsdrm + GLES2. Vsync fora: o ritmo é o relógio do core.
        sdl3::hint::set("SDL_RENDER_DRIVER", "opengl,opengles2,gpu,software");
        sdl3::hint::set("SDL_RENDER_VSYNC", "0");
        let video = sdl.video().map_err(|e| anyhow!("vídeo: {e}"))?;
        let audio_sys = sdl.audio().map_err(|e| anyhow!("áudio: {e}"))?;
        let pad_sys = sdl.gamepad().map_err(|e| anyhow!("gamepad: {e}"))?;
        let events = sdl.event_pump().map_err(|e| anyhow!("eventos: {e}"))?;

        let mut builder = video.window("RetroPlay_OS", cfg.width, cfg.height);
        builder.position_centered();
        if fullscreen {
            builder.fullscreen();
        }
        if headless {
            builder.hidden();
        }
        let window = builder.build().map_err(|e| anyhow!("janela: {e}"))?;
        let canvas = window.into_canvas();
        log::info!("vídeo: {} | renderer: {}", video.current_video_driver(), canvas.renderer_name);
        if canvas.renderer_name == "software" {
            // Sem GPU: sem bilinear na malha do tubo e lento. No Pi, falta o
            // driver da mesa (libgl1-mesa-dri, vc4/v3d).
            log::warn!("renderer por software: confira o driver da GPU (libgl1-mesa-dri)");
        }
        sdl.mouse().show_cursor(false);

        let mut pads = Pads::default();
        pads.sync(&pad_sys);
        Ok(Session {
            _sdl: sdl,
            canvas,
            events,
            pad_sys,
            audio_sys,
            pads,
            cfg,
            prev: [Joypad::default(); MAX_PADS],
        })
    }

    /// Esvazia a fila de eventos (controles entrando e saindo, fechar).
    pub fn poll(&mut self) -> Poll {
        let mut out = Poll::default();
        for ev in self.events.poll_iter() {
            match ev {
                Event::Quit { .. } => out.quit = true,
                Event::KeyDown { keycode: Some(Keycode::Escape), .. } => out.quit = true,
                Event::GamepadAdded { .. } | Event::GamepadRemoved { .. } => self.pads.sync(&self.pad_sys),
                _ => {}
            }
        }
        out
    }

    /// O estado de todas as portas agora.
    pub fn input(&self) -> [Joypad; MAX_PADS] {
        self.pads.read(&self.events.keyboard_state())
    }

    /// Botões que acabaram de ser apertados, de qualquer controle (o menu
    /// aceita todos), e os que estão segurados.
    pub fn menu_input(&mut self) -> (Joypad, Joypad) {
        let now = self.input();
        let mut pressed = 0u16;
        let mut held = 0u16;
        for (n, p) in now.iter().zip(self.prev.iter()) {
            pressed |= n.0 & !p.0;
            held |= n.0;
        }
        self.prev = now;
        (Joypad(pressed), Joypad(held))
    }

    /// Esquece o que estava apertado (ao voltar do jogo, o A que ligou o
    /// jogo não pode contar como um A novo no menu).
    pub fn reset_menu_input(&mut self) {
        self.prev = self.input();
    }

    pub fn output_size(&self) -> (u32, u32) {
        self.canvas.output_size().unwrap_or((self.cfg.width, self.cfg.height))
    }

    pub fn connected_pads(&self) -> usize {
        self.pads.count()
    }
}
