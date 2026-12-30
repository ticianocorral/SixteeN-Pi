//! O console do SixteeN Pi e o que ele precisa: pasta, extensões, core
//! libretro e o sinal de vídeo da época.

/// O console. Só o Super Nintendo desde a 1.0.0 (NES, Mega Drive e Game
/// Boy saíram com os Extras); o tipo continua porque o nome dele está nos
/// caminhos do cartão (`jogos/snes`, `saves/snes`, `assets/snes`) e nos
/// pedidos do Zaparoo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Console {
    Snes,
}

/// O cabo com que o console chegava na TV da época. Hoje só informa (o
/// filtro RF do blargg saiu na 1.9.0; a imagem é só bilinear e a curva).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signal {
    /// Antena: composto mole com ruído de RF. O SNES vinha com o adaptador
    /// RF na caixa.
    Rf,
    /// Cabo AV composto, sem o ruído da antena.
    Composite,
}

impl Console {
    pub const ALL: [Console; 1] = [Console::Snes];

    /// Nome da subpasta dentro da pasta de jogos (`jogos/snes/...`).
    pub fn dir_name(self) -> &'static str {
        "snes"
    }

    pub fn label(self) -> &'static str {
        "SUPER NINTENDO"
    }

    /// Extensões aceitas, em minúsculas e sem o ponto. `sixt` é o
    /// contêiner do SixteeN.
    pub fn extensions(self) -> &'static [&'static str] {
        &["sfc", "smc", "zip", "sixt"]
    }

    /// O core libretro (nome do `.so` sem `_libretro.so`).
    pub fn core(self) -> &'static str {
        "snes9x"
    }

    /// O sinal padrão: a imagem que a pessoa via na época.
    pub fn signal(self) -> Signal {
        Signal::Rf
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
        assert_eq!(Console::Snes.signal(), Signal::Rf);
    }

    #[test]
    fn snes_uses_current_snes9x() {
        assert_eq!(Console::Snes.core(), "snes9x");
    }

    #[test]
    fn extensions_are_case_insensitive() {
        assert!(Console::Snes.accepts("SFC"));
        assert!(!Console::Snes.accepts("nes"));
        assert!(!Console::Snes.accepts("gbc"));
    }
}
