//! A mídia física que aparece entrando no console quando um cartão é lido:
//! o cartucho, com a foto real do jogo.
//!
//! As fotos vêm do SixteeN (`assets/cartridge/`, cartuchos de SNES de
//! frente), já reduzidas pelo script de importação para o tamanho exato em que aparecem
//! em 720p. Sem foto, o SixteeN Pi desenha uma mídia genérica com a capa do jogo
//! como etiqueta.

use std::path::{Path, PathBuf};

use crate::Console;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Media {
    /// Cartucho: desce no slot por cima do console.
    Cartridge,
}

/// Tamanho do cartucho na tela de inserção, em pixels de 1280×720 (30% da
/// largura). Mesma proporção das fotos do SixteeN (1700×1086). A importação
/// gera a foto exatamente neste tamanho: desenho 1:1, sem zoom.
pub const CARTRIDGE_BOX: (u32, u32) = (384, 246);
/// A caixa da logo do jogo no painel do "4:3 + console" (a barra da direita
/// tem 284 px úteis em 720p).
pub const LOGO_BOX: (u32, u32) = (284, 120);

impl Console {
    pub fn media(self) -> Media {
        match self {
            Console::Nes | Console::Snes | Console::Genesis | Console::Gb => Media::Cartridge,
        }
    }

    /// Subpasta da arte da mídia dentro de `assets/<console>/`: `cart/` em
    /// todos.
    pub fn media_dir(self) -> &'static str {
        "cart"
    }
}

impl Media {
    pub fn box_size(self) -> (u32, u32) {
        match self {
            Media::Cartridge => CARTRIDGE_BOX,
        }
    }
}

/// O que desenhar entrando no console.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MediaArt {
    /// A foto do cartucho daquele jogo.
    Photo(PathBuf),
    /// Mídia genérica no formato do console, com a capa como etiqueta
    /// (ou só o nome, se nem capa houver).
    Generic { label: Option<PathBuf> },
}

/// A capa de `game`: o `box` de dentro do `.sixt`, se ele tiver, ou
/// `assets/<console>/cover/<nome>.png` (que pode não existir).
pub fn cover_path(media_root: &Path, console: Console, game: &Path) -> PathBuf {
    from_sixt(game, &["box.png", "box.jpg", "box.jpeg"]).unwrap_or_else(|| asset_path(media_root, console, game, "cover"))
}

/// A contracapa de `game`: a do `.sixt` ou
/// `assets/<console>/backcover/<nome>.png` (que pode não existir).
pub fn back_cover_path(media_root: &Path, console: Console, game: &Path) -> PathBuf {
    from_sixt(game, &["backcover.jpg", "backcover.png", "backcover.jpeg"])
        .unwrap_or_else(|| asset_path(media_root, console, game, "backcover"))
}

/// A logo do jogo: a do `.sixt` ou `assets/<console>/logo/<nome>.png`.
pub fn logo_path(media_root: &Path, console: Console, game: &Path) -> PathBuf {
    from_sixt(game, &["logo.png", "logo.jpg", "logo.jpeg"]).unwrap_or_else(|| asset_path(media_root, console, game, "logo"))
}

fn from_sixt(game: &Path, names: &[&str]) -> Option<PathBuf> {
    crate::sixt::of_game(game)?.first(names)
}

fn asset_path(media_root: &Path, console: Console, game: &Path, dir: &str) -> PathBuf {
    let stem = game.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    media_root.join(console.dir_name()).join(dir).join(format!("{stem}.png"))
}

/// Procura a arte da mídia de `game`: a do `.sixt` (o bloco do cartucho e
/// o `box` como etiqueta), e depois em `assets/<console>/`:
/// `cart/<nome>.png` (o cartucho), e `cover/<nome>.png`
/// para a etiqueta genérica. `<nome>` é o nome do arquivo da ROM sem a
/// extensão, o mesmo casamento do SixteeN.
pub fn media_art(media_root: &Path, console: Console, game: &Path) -> MediaArt {
    if let Some(cart) = from_sixt(game, &[crate::sixt::CART]) {
        return MediaArt::Photo(cart);
    }
    let Some(stem) = game.file_stem().and_then(|s| s.to_str()) else {
        return MediaArt::Generic { label: None };
    };
    let base = media_root.join(console.dir_name());
    let photo = base.join(console.media_dir()).join(format!("{stem}.png"));
    if photo.is_file() {
        return MediaArt::Photo(photo);
    }
    let cover = cover_path(media_root, console, game);
    MediaArt::Generic {
        label: crate::sixt::exists(&cover).then_some(cover),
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
        assert_eq!(Console::Gb.media(), Media::Cartridge);
    }

    #[test]
    fn photo_then_cover_then_nothing() {
        let root = std::env::temp_dir().join(format!("retroplay-media-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("snes/cart")).unwrap();
        fs::create_dir_all(root.join("nes/cover")).unwrap();
        fs::write(root.join("snes/cart/Donkey Kong Country (USA).png"), b"").unwrap();
        fs::write(root.join("nes/cover/Battletoads (USA).png"), b"").unwrap();

        assert_eq!(
            media_art(&root, Console::Snes, Path::new("/j/snes/Donkey Kong Country (USA).sfc")),
            MediaArt::Photo(root.join("snes/cart/Donkey Kong Country (USA).png"))
        );
        assert_eq!(
            media_art(&root, Console::Nes, Path::new("/j/nes/Battletoads (USA).nes")),
            MediaArt::Generic { label: Some(root.join("nes/cover/Battletoads (USA).png")) }
        );
        assert_eq!(
            media_art(&root, Console::Genesis, Path::new("/j/genesis/Sonic (USA).md")),
            MediaArt::Generic { label: None }
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_sixt_supplies_its_own_art_before_assets() {
        let root = std::env::temp_dir().join(format!("retroplay-media-sixt-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("snes/cover")).unwrap();
        fs::create_dir_all(root.join("snes/logo")).unwrap();
        fs::write(root.join("snes/cover/Game (USA).png"), b"").unwrap();
        fs::write(root.join("snes/logo/Game (USA).png"), b"").unwrap();
        let full = root.join("Game (USA).sixt");
        let mut b = crate::sixt::Builder::new(b"rom", "Game (USA).sfc");
        b.cover(b"cart".to_vec());
        b.asset("box.jpg", b"box".to_vec()).unwrap();
        b.write(&full).unwrap();
        assert_eq!(media_art(&root, Console::Snes, &full), MediaArt::Photo(full.join("cart.png")));
        assert_eq!(cover_path(&root, Console::Snes, &full), full.join("box.jpg"));
        // Sem logo no .sixt: a de assets/.
        assert_eq!(logo_path(&root, Console::Snes, &full), root.join("snes/logo/Game (USA).png"));

        // Sem cartucho: etiqueta genérica com o box de dentro.
        let bare = root.join("Bare (USA).sixt");
        let mut b = crate::sixt::Builder::new(b"rom", "Bare (USA).sfc");
        b.asset("box.png", b"box".to_vec()).unwrap();
        b.write(&bare).unwrap();
        assert_eq!(media_art(&root, Console::Snes, &bare), MediaArt::Generic { label: Some(bare.join("box.png")) });
        let _ = fs::remove_dir_all(&root);
    }
}
