//! O barulho do cartucho no console, o mesmo do SixteeN: gravações reais
//! embutidas no binário (ver `assets/sfx/CREDITS.md`), e o movimento do
//! cartucho casado com as batidas de cada uma.

use sdl3::audio::{AudioFormat, AudioSpec, AudioStreamOwner};

const RATE: i32 = 22_050;
/// O som começa tantos segundos depois da tela: dá tempo de a TV ver o
/// cartucho fora e de o áudio do HDMI acordar.
pub const START_S: f32 = 0.25;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sfx {
    Insert,
    Eject,
}

/// (segundo do som, quanto do cartucho está dentro: 0 fora, 1 encaixado).
/// Cada trecho termina numa batida da gravação.
type Track = &'static [(f32, f32)];
const INSERT: Track = &[(0.0, 0.0), (0.3, 0.0), (0.4, 0.14), (0.52, 0.14), (0.68, 0.62), (0.95, 0.68), (1.08, 1.0)];
const EJECT: Track = &[(0.0, 1.0), (0.45, 1.0), (0.55, 0.9), (0.8, 0.86), (0.95, 0.45), (1.05, 0.38), (1.3, 0.0)];
/// (segundo da batida, quantos pixels o console balança).
const INSERT_KICKS: &[(f32, f32)] = &[(0.4, 1.0), (0.68, 1.5), (1.08, 3.0)];
const EJECT_KICKS: &[(f32, f32)] = &[(0.55, 1.0), (0.95, 2.0)];

impl Sfx {
    fn wav(self) -> &'static [u8] {
        match self {
            Sfx::Insert => include_bytes!("../assets/sfx/insert.wav"),
            Sfx::Eject => include_bytes!("../assets/sfx/eject.wav"),
        }
    }

    /// Onde o cartucho está (0 fora, 1 encaixado) e quanto o console
    /// balança, `t` segundos depois de a tela aparecer.
    pub fn motion(self, t: f32) -> (f32, f32) {
        let t = t - START_S;
        let (track, kicks) = match self {
            Sfx::Insert => (INSERT, INSERT_KICKS),
            Sfx::Eject => (EJECT, EJECT_KICKS),
        };
        let pos = match track.iter().position(|p| t < p.0) {
            Some(0) => track[0].1,
            Some(i) => {
                let ((a, x), (b, y)) = (track[i - 1], track[i]);
                let u = (t - a) / (b - a);
                x + (y - x) * u * u * (1.6 - 0.6 * u)
            }
            None => track[track.len() - 1].1,
        };
        let kick = kicks
            .iter()
            .filter(|(at, _)| t > *at && t < at + 0.1)
            .map(|(at, px)| px * ((t - at) / 0.1 * std::f32::consts::PI).sin())
            .sum();
        (pos, kick)
    }
}

/// As amostras de um WAV nosso (PCM mono de 16 bits). Outro formato: `None`.
fn samples(wav: &[u8]) -> Option<Vec<i16>> {
    if wav.get(0..4)? != b"RIFF" || wav.get(8..12)? != b"WAVE" {
        return None;
    }
    let mut at = 12;
    loop {
        let len = u32::from_le_bytes(wav.get(at + 4..at + 8)?.try_into().ok()?) as usize;
        if wav.get(at..at + 4)? == b"data" {
            let end = (at + 8 + len).min(wav.len());
            return Some(wav[at + 8..end].as_chunks::<2>().0.iter().map(|c| i16::from_le_bytes(*c)).collect());
        }
        at += 8 + len + (len & 1);
    }
}

/// O som da tela do cartucho. A saída abre junto com a tela, em silêncio, e
/// o som entra em `START_S`: abrir o áudio na hora atrasaria a batida.
#[derive(Default)]
pub struct Foley {
    stream: Option<AudioStreamOwner>,
    playing: Option<(Sfx, bool)>,
}

impl Foley {
    /// Chamado a cada quadro: qual som a tela de agora pede e há quantos
    /// segundos ela está aberta (`None`: outra tela).
    pub fn update(&mut self, audio: &sdl3::AudioSubsystem, cue: Option<(Sfx, f32)>) {
        let Some((sfx, t)) = cue else {
            // Some logo que a tela fecha; o jogo abre a saída dele.
            if self.playing.take().is_some() {
                self.stream = None;
            }
            return;
        };
        if self.playing.map(|p| p.0) != Some(sfx) {
            let spec = AudioSpec::new(Some(RATE), Some(1), Some(AudioFormat::S16LE));
            self.stream = audio
                .default_playback_device()
                .open_device_stream(Some(&spec))
                .and_then(|st| st.resume().map(|_| st))
                .map_err(|e| log::warn!("sem som do cartucho: {e}"))
                .ok();
            self.playing = Some((sfx, false));
        }
        if t >= START_S && self.playing == Some((sfx, false)) {
            self.playing = Some((sfx, true));
            if let (Some(st), Some(pcm)) = (&self.stream, samples(sfx.wav())) {
                if let Err(e) = st.put_data_i16(&pcm) {
                    log::warn!("som do cartucho: {e}");
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_recordings_decode() {
        for (sfx, secs) in [(Sfx::Insert, 1.2), (Sfx::Eject, 1.3)] {
            let n = samples(sfx.wav()).unwrap().len() as f32 / RATE as f32;
            assert!((n - secs).abs() < 0.05, "{sfx:?}: {n} s");
        }
        assert_eq!(samples(b"RIFF"), None);
    }

    #[test]
    fn the_cartridge_ends_where_it_should() {
        assert_eq!(Sfx::Insert.motion(0.0), (0.0, 0.0));
        assert_eq!(Sfx::Insert.motion(9.0), (1.0, 0.0));
        assert_eq!(Sfx::Eject.motion(0.0), (1.0, 0.0));
        assert_eq!(Sfx::Eject.motion(9.0), (0.0, 0.0));
        // Encaixado na última batida, com o tranco logo depois.
        assert!((Sfx::Insert.motion(START_S + 1.08).0 - 1.0).abs() < 1e-3);
        assert!(Sfx::Insert.motion(START_S + 1.13).1 > 2.0);
    }
}
