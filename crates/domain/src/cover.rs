//! Tamanho da capa na lista de jogos. A capa nunca é ampliada: o script de
//! importação gera cada PNG já na altura da lista, e uma arte menor aparece no
//! tamanho dela, centralizada. Ampliar é o que deixa a capa pixelada.

/// A caixa da capa na tela de jogos, em pixels de 1280×720. A altura manda:
/// a largura tem folga para a capa deitada mais larga (1,47:1), então todas
/// saem com 388 px de altura (a do Final Fight Guy).
pub const COVER_BOX: (u32, u32) = (600, 388);

/// Encaixa `src` dentro de `boxed` mantendo a proporção, só reduzindo.
/// Devolve o tamanho final em pixels.
pub fn fit_without_upscale(src: (u32, u32), boxed: (u32, u32)) -> (u32, u32) {
    let (sw, sh) = src;
    let (bw, bh) = boxed;
    if sw == 0 || sh == 0 {
        return (0, 0);
    }
    if sw <= bw && sh <= bh {
        return (sw, sh);
    }
    // Escala pelo lado que estoura mais; arredonda para baixo para nunca
    // passar do quadro.
    if (sw as u64) * (bh as u64) >= (sh as u64) * (bw as u64) {
        (bw, ((sh as u64 * bw as u64) / sw as u64) as u32)
    } else {
        (((sw as u64 * bh as u64) / sh as u64) as u32, bh)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_size_is_one_to_one() {
        assert_eq!(fit_without_upscale((600, 388), COVER_BOX), (600, 388));
    }

    #[test]
    fn small_art_is_never_upscaled() {
        assert_eq!(fit_without_upscale((256, 224), COVER_BOX), (256, 224));
    }

    #[test]
    fn big_art_shrinks_keeping_ratio() {
        assert_eq!(fit_without_upscale((2000, 1500), COVER_BOX), (517, 388));
        assert_eq!(fit_without_upscale((1000, 1000), COVER_BOX), (388, 388));
        assert_eq!(fit_without_upscale((1400, 420), COVER_BOX), (600, 180));
    }

    #[test]
    fn snes_covers_all_get_the_same_height() {
        // Final Fight Guy, a comum, a mais larga e a em pé (japonesa).
        for src in [(2077, 1440), (1971, 1440), (1062, 721), (784, 1440)] {
            assert_eq!(fit_without_upscale(src, COVER_BOX).1, 388, "{src:?}");
        }
    }
}
