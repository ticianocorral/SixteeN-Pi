//! O manual do jogo em imagens, igual ao do SixteeN: uma pasta por jogo em
//! `assets/<console>/manual/<nome da ROM>/` com uma imagem por página
//! (`001.jpg`, `002.jpg`...), lidas em ordem natural (`2` antes de `10`).
//! Aceita JPEG, PNG e BMP. Também vale um arquivo só (`<nome>.jpg`) como
//! manual de uma página. O nome é o da ROM sem a extensão; se não houver,
//! vale o mesmo nome sem os sufixos entre parênteses, do último para o
//! primeiro (`Game (USA) (Rev 1)` → `Game (USA)` → `Game`).
//!
//! Um jogo em `.sixt` traz o manual dentro dele (`manual/001.jpg`... ou
//! `manual.jpg`), e esse vale antes da pasta `assets/`. O `manual.pdf` do
//! SixteeN não abre aqui (o Pi não tem leitor de PDF).

use crate::Console;
use std::path::{Path, PathBuf};

const EXTS: &[&str] = &["jpg", "jpeg", "png", "bmp"];

fn is_image(p: &Path) -> bool {
    let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
    // `._x.jpg` e afins: o que o macOS espalha pelos compartilhamentos.
    !name.starts_with('.')
        && p.extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| EXTS.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

/// O nome (de arquivo ou de asset do `.sixt`) é de uma página em imagem?
pub fn is_page_name(name: &str) -> bool {
    is_image(Path::new(name))
}

/// Chave de ordenação natural: blocos de dígitos comparam como número.
fn natural_key(s: &str) -> Vec<(u8, u64, String)> {
    let mut out = Vec::new();
    let lower = s.to_lowercase();
    let mut chars = lower.chars().peekable();
    while let Some(&c) = chars.peek() {
        let mut run = String::new();
        let digit = c.is_ascii_digit();
        while let Some(&c) = chars.peek() {
            if c.is_ascii_digit() != digit {
                break;
            }
            run.push(c);
            chars.next();
        }
        if digit {
            out.push((0, run.parse().unwrap_or(u64::MAX), run));
        } else {
            out.push((1, 0, run));
        }
    }
    out
}

/// Nomes a tentar: o stem inteiro e depois sem cada sufixo ` (...)`.
fn candidates(stem: &str) -> Vec<String> {
    let mut out = vec![stem.to_string()];
    let mut cur = stem.to_string();
    while cur.ends_with(')') {
        match cur.rfind(" (") {
            Some(i) => {
                cur.truncate(i);
                out.push(cur.clone());
            }
            None => break,
        }
    }
    out
}

/// As páginas do manual de `game`, em ordem; `None` sem manual.
pub fn find_manual(media_root: &Path, console: Console, game: &Path) -> Option<Vec<PathBuf>> {
    if let Some(s) = crate::sixt::of_game(game) {
        let mut pages = s.manual_pages();
        if !pages.is_empty() {
            pages.sort_by_key(|p| natural_key(p.file_name().and_then(|n| n.to_str()).unwrap_or("")));
            return Some(pages);
        }
        if let Some(one) = s.first(&["manual.jpg", "manual.jpeg", "manual.png", "manual.bmp"]) {
            return Some(vec![one]);
        }
    }
    let stem = game.file_stem()?.to_str()?;
    let dir = media_root.join(console.dir_name()).join("manual");
    for cand in candidates(stem) {
        let folder = dir.join(&cand);
        if folder.is_dir() {
            let mut pages: Vec<PathBuf> = std::fs::read_dir(&folder)
                .ok()?
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.is_file() && is_image(p))
                .collect();
            if !pages.is_empty() {
                pages.sort_by_key(|p| natural_key(p.file_name().and_then(|n| n.to_str()).unwrap_or("")));
                return Some(pages);
            }
        }
        for ext in EXTS {
            let single = dir.join(format!("{cand}.{ext}"));
            if single.is_file() {
                return Some(vec![single]);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("retroplay-manual-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn pages_in_natural_order_skipping_junk() {
        let root = tmp("order");
        let dir = root.join("snes/manual/Aladdin (USA)");
        fs::create_dir_all(&dir).unwrap();
        for n in ["10.jpg", "2.jpg", "1.PNG", "._1.jpg", "notas.txt", ".DS_Store"] {
            fs::write(dir.join(n), b"").unwrap();
        }
        let pages = find_manual(&root, Console::Snes, Path::new("/roms/Aladdin (USA).sfc")).unwrap();
        let names: Vec<_> = pages.iter().map(|p| p.file_name().unwrap().to_str().unwrap()).collect();
        assert_eq!(names, ["1.PNG", "2.jpg", "10.jpg"]);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn falls_back_to_name_without_suffixes_and_single_file() {
        let root = tmp("fallback");
        fs::create_dir_all(root.join("snes/manual/Game (USA)")).unwrap();
        fs::write(root.join("snes/manual/Game (USA)/001.jpg"), b"").unwrap();
        fs::write(root.join("snes/manual/Solo.png"), b"").unwrap();
        let g = find_manual(&root, Console::Snes, Path::new("Game (USA) (Rev 1).sfc")).unwrap();
        assert_eq!(g.len(), 1);
        let s = find_manual(&root, Console::Snes, Path::new("Solo (Japan).sfc")).unwrap();
        assert!(s[0].ends_with("Solo.png"));
        assert!(find_manual(&root, Console::Snes, Path::new("Nada.sfc")).is_none());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_sixt_brings_its_own_manual() {
        let root = tmp("sixt");
        fs::create_dir_all(root.join("snes/manual/Game (USA)")).unwrap();
        fs::write(root.join("snes/manual/Game (USA)/001.jpg"), b"").unwrap();
        let game = root.join("Game (USA).sixt");
        let mut b = crate::sixt::Builder::new(b"rom", "Game (USA).sfc");
        for n in ["manual/10.jpg", "manual/2.jpg", "manual/leia.txt"] {
            b.asset(n, b"p".to_vec()).unwrap();
        }
        b.write(&game).unwrap();
        let pages = find_manual(&root, Console::Snes, &game).unwrap();
        assert_eq!(pages, [game.join("manual/2.jpg"), game.join("manual/10.jpg")]);
        let _ = fs::remove_dir_all(&root);
    }
}
