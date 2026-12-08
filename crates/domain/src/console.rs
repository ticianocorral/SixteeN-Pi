//! Os quatro consoles e o que cada um precisa: pasta, extensões, core
//! libretro e o sinal de vídeo da época.

/// Os consoles suportados, na ordem em que aparecem na tela de console.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Console {
    Nes,
    Snes,
    Psx,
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
    /// Cabo AV composto, sem o ruído da antena. O PlayStation já vinha com
    /// o cabo AV na caixa.
    Composite,
}

impl Console {
    pub const ALL: [Console; 5] = [Console::Nes, Console::Snes, Console::Psx, Console::Genesis, Console::Gb];

    /// Nome da subpasta dentro da pasta de jogos (`jogos/snes/...`).
    pub fn dir_name(self) -> &'static str {
        match self {
            Console::Nes => "nes",
            Console::Snes => "snes",
            Console::Psx => "psx",
            Console::Genesis => "genesis",
            Console::Gb => "gameboy",
        }
    }

    /// Nome mostrado na tela de console.
    pub fn label(self) -> &'static str {
        match self {
            Console::Nes => "NES",
            Console::Snes => "SUPER NINTENDO",
            Console::Psx => "PLAYSTATION",
            Console::Genesis => "MEGA DRIVE",
            Console::Gb => "GAME BOY",
        }
    }

    /// Extensões aceitas, em minúsculas e sem o ponto. PSX só aceita CHD
    /// (e `.m3u` para multi-disco), como no PolystnX.
    pub fn extensions(self) -> &'static [&'static str] {
        match self {
            Console::Nes => &["nes", "zip"],
            Console::Snes => &["sfc", "smc", "zip"],
            Console::Psx => &["chd", "m3u"],
            Console::Genesis => &["md", "gen", "smd", "bin", "zip"],
            Console::Gb => &["gb", "gbc", "zip"],
        }
    }

    /// O core libretro (nome do `.so` sem `_libretro.so`).
    pub fn core(self) -> &'static str {
        match self {
            Console::Nes => "fceumm",
            Console::Snes => "snes9x",
            Console::Psx => "pcsx_rearmed",
            Console::Genesis => "picodrive",
            Console::Gb => "gambatte",
        }
    }

    /// O sinal padrão: a imagem que a pessoa via na época.
    pub fn signal(self) -> Signal {
        match self {
            Console::Psx => Signal::Composite,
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
        assert_eq!(Console::Psx.signal(), Signal::Composite);
    }

    #[test]
    fn snes_uses_current_snes9x() {
        assert_eq!(Console::Snes.core(), "snes9x");
    }

    #[test]
    fn extensions_are_case_insensitive() {
        assert!(Console::Snes.accepts("SFC"));
        assert!(Console::Psx.accepts("chd"));
        assert!(!Console::Psx.accepts("bin"));
    }
}
