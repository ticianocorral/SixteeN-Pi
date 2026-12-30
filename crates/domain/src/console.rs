//! Os consoles e o que cada um precisa: pasta, extensões, core
//! libretro e o sinal de vídeo da época.

/// Os consoles suportados, na ordem em que aparecem na tela de console.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Console {
    Nes,
    Snes,
    Genesis,
    /// Game Boy e Game Boy Color (o core `gambatte` roda os dois).
    Gb,
}

/// O cabo com que o console chegava na TV da época. Hoje só informa (o
/// filtro RF do blargg saiu na 1.9.0; a imagem é só bilinear e a curva).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signal {
    /// Antena: composto mole com ruído de RF. NES, SNES e Genesis vinham
    /// com o adaptador RF na caixa.
    Rf,
    /// Cabo AV composto, sem o ruído da antena.
    Composite,
}

impl Console {
    pub const ALL: [Console; 4] = [Console::Nes, Console::Snes, Console::Genesis, Console::Gb];

    /// Nome da subpasta dentro da pasta de jogos (`jogos/snes/...`).
    pub fn dir_name(self) -> &'static str {
        match self {
            Console::Nes => "nes",
            Console::Snes => "snes",
            Console::Genesis => "genesis",
            Console::Gb => "gameboy",
        }
    }

    /// Nome mostrado na tela de console.
    pub fn label(self) -> &'static str {
        match self {
            Console::Nes => "NES",
            Console::Snes => "SUPER NINTENDO",
            Console::Genesis => "MEGA DRIVE",
            Console::Gb => "GAME BOY",
        }
    }

    /// Extensões aceitas, em minúsculas e sem o ponto. `zip` e `sixt` (o
    /// contêiner do SixteeN) valem em todos: a pasta diz o console.
    pub fn extensions(self) -> &'static [&'static str] {
        match self {
            Console::Nes => &["nes", "zip", "sixt"],
            Console::Snes => &["sfc", "smc", "zip", "sixt"],
            Console::Genesis => &["md", "gen", "smd", "bin", "zip", "sixt"],
            Console::Gb => &["gb", "gbc", "zip", "sixt"],
        }
    }

    /// O core libretro (nome do `.so` sem `_libretro.so`).
    pub fn core(self) -> &'static str {
        match self {
            Console::Nes => "fceumm",
            Console::Snes => "snes9x",
            Console::Genesis => "picodrive",
            Console::Gb => "gambatte",
        }
    }

    /// O sinal padrão: a imagem que a pessoa via na época.
    pub fn signal(self) -> Signal {
        match self {
            Console::Nes | Console::Snes | Console::Genesis | Console::Gb => Signal::Rf,
        }
    }

    pub fn accepts(self, ext: &str) -> bool {
        let ext = ext.to_ascii_lowercase();
        self.extensions().iter().any(|e| *e == ext)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signal_of_the_era() {
        assert_eq!(Console::Nes.signal(), Signal::Rf);
        assert_eq!(Console::Snes.signal(), Signal::Rf);
        assert_eq!(Console::Genesis.signal(), Signal::Rf);
        assert_eq!(Console::Gb.signal(), Signal::Rf);
    }

    #[test]
    fn snes_uses_current_snes9x() {
        assert_eq!(Console::Snes.core(), "snes9x");
    }

    #[test]
    fn extensions_are_case_insensitive() {
        assert!(Console::Snes.accepts("SFC"));
        assert!(Console::Gb.accepts("GBC"));
        assert!(!Console::Gb.accepts("sfc"));
    }
}
