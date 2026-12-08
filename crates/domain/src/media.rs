//! A mídia física que aparece entrando no console quando um cartão é lido:
//! o cartucho (NES, SNES, Genesis) ou o CD (PSX), com a foto real do jogo.
//!
//! As fotos vêm do SixteeN (`assets/cartridge/`, cartuchos de SNES de
//! frente) e do PolystnX (`assets/disc/`, a face impressa do CD), já
//! reduzidas pelo script de importação para o tamanho exato em que aparecem
//! em 720p. Sem foto, o SixteeN Pi desenha uma mídia genérica com a capa do jogo
//! como etiqueta.

use std::path::{Path, PathBuf};

use crate::Console;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Media {
    /// Cartucho: desce no slot por cima do console.
    Cartridge,
    /// CD: a tampa abre, o disco gira e assenta.
    Disc,
}

/// Tamanho do cartucho na tela de inserção, em pixels de 1280×720 (30% da
/// largura). Mesma proporção das fotos do SixteeN (1700×1086). A importação
/// gera a foto exatamente neste tamanho: desenho 1:1, sem zoom.
pub const CARTRIDGE_BOX: (u32, u32) = (384, 246);
/// A caixa da logo do jogo no painel do "4:3 + console" (a barra da direita
/// tem 284 px úteis em 720p).
pub const LOGO_BOX: (u32, u32) = (284, 120);
/// Tamanho do CD na tela de inserção.
pub const DISC_BOX: (u32, u32) = (324, 324);

impl Console {
    pub fn media(self) -> Media {
        match self {
            Console::Psx => Media::Disc,
            Console::Nes | Console::Snes | Console::Genesis | Console::Gb => Media::Cartridge,
        }
    }

    /// Subpasta da arte da mídia dentro de `assets/<console>/`: `cart/` em
    /// todos (no PSX, a foto do CD).
    pub fn media_dir(self) -> &'static str {
        "cart"
    }
}

impl Media {
    pub fn box_size(self) -> (u32, u32) {
        match self {
            Media::Cartridge => CARTRIDGE_BOX,
            Media::Disc => DISC_BOX,
        }
    }
}

/// O que desenhar entrando no console.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MediaArt {
    /// A foto do cartucho ou do CD daquele jogo.
    Photo(PathBuf),
    /// Mídia genérica no formato do console, com a capa como etiqueta
    /// (ou só o nome, se nem capa houver).
    Generic { label: Option<PathBuf> },
}

/// Procura a arte da mídia de `game` em `assets/<console>/`:
/// `cart/<nome>.png` (cartucho ou CD), e depois `cover/<nome>.png`
/// para a etiqueta genérica. `<nome>` é o nome do arquivo da ROM sem a
/// extensão, o mesmo casamento do SixteeN. Para um `.m3u` de PSX vale o
/// nome do `.m3u`.
pub fn media_art(media_root: &Path, console: Console, game: &Path) -> MediaArt {
    let Some(stem) = game.file_stem().and_then(|s| s.to_str()) else {
        return MediaArt::Generic { label: None };
    };
    let base = media_root.join(console.dir_name());
    let photo = base.join(console.media_dir()).join(format!("{stem}.png"));
    if photo.is_file() {
        return MediaArt::Photo(photo);
    }
    let cover = base.join("cover").join(format!("{stem}.png"));
    MediaArt::Generic {
        label: cover.is_file().then_some(cover),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn media_per_console() {
        assert_eq!(Console::Snes.media(), Media::Cartridge);
        assert_eq!(Console::Nes.media(), Media::Cartridge);
        assert_eq!(Console::Genesis.media(), Media::Cartridge);
        assert_eq!(Console::Psx.media(), Media::Disc);
    }

    #[test]
    fn photo_then_cover_then_nothing() {
        let root = std::env::temp_dir().join(format!("retroplay-media-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("snes/cart")).unwrap();
        fs::create_dir_all(root.join("psx/cover")).unwrap();
        fs::write(root.join("snes/cart/Donkey Kong Country (USA).png"), b"").unwrap();
        fs::write(root.join("psx/cover/Tekken 3 (USA).png"), b"").unwrap();

        assert_eq!(
            media_art(&root, Console::Snes, Path::new("/j/snes/Donkey Kong Country (USA).sfc")),
            MediaArt::Photo(root.join("snes/cart/Donkey Kong Country (USA).png"))
        );
        assert_eq!(
            media_art(&root, Console::Psx, Path::new("/j/psx/Tekken 3 (USA).chd")),
            MediaArt::Generic { label: Some(root.join("psx/cover/Tekken 3 (USA).png")) }
        );
        assert_eq!(
            media_art(&root, Console::Genesis, Path::new("/j/genesis/Sonic (USA).md")),
            MediaArt::Generic { label: None }
        );
        let _ = fs::remove_dir_all(&root);
    }
}
