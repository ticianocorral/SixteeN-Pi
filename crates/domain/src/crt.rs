//! O formato do tubo, igual ao do SixteeN (`platform/src/cabinet/geometry.rs`
//! e `tv.rs`): a imagem é desenhada numa malha de 32×32 cuja posição dos
//! vértices sofre um barril. As bordas abaulam e os cantos são puxados para o
//! centro. É isso que dá o canto arredondado da TV de tubo: não é recorte, é
//! a imagem inteira curvando. Os cantos ainda escurecem (vinheta nas cores
//! dos vértices) e o vidro ganha o brilho por cima.
//!
//! As coordenadas de textura continuam uma grade reta, então é a imagem
//! que curva, não só o contorno. A malha é pura geometria (SDL
//! `render_geometry`), barata no Pi 3: 1.089 vértices, refeitos só quando
//! o tamanho ou a curvatura mudam.

use crate::Signal;

/// Curvatura do tubo (0 = vidro plano). `CRT_WARP` do SixteeN.
pub const CRT_WARP: f32 = 0.06;
/// Quanto os cantos escurecem. `CRT_VIGNETTE` do SixteeN.
pub const CRT_VIGNETTE: f32 = 0.22;
/// Resolução da malha. `CRT_GRID` do SixteeN.
pub const CRT_GRID: usize = 32;
/// Resolução da malha do brilho do vidro (`build_glass_sheen`).
pub const SHEEN_GRID: usize = 24;

impl Signal {
    /// A curvatura de cada visual, como `ScreenLook::warp` do SixteeN: RF e
    /// composto usam o tubo comum de TV.
    pub fn warp(self) -> f32 {
        match self {
            Signal::Rf | Signal::Composite => CRT_WARP,
        }
    }
}

/// O barril: de `(cx, cy)` em -1..1 para a posição curvada, também em -1..1.
/// Os cantos andam para o centro, o meio das bordas fica no lugar.
pub fn barrel(cx: f32, cy: f32, warp: f32) -> (f32, f32) {
    (cx * (1.0 - warp * cy * cy), cy * (1.0 - warp * cx * cx))
}

/// Brilho do vértice (0..1): 1 no centro, caindo para os cantos.
pub fn vignette(cx: f32, cy: f32) -> f32 {
    let r2 = (cx * cx + cy * cy).min(2.0) / 2.0;
    (1.0 - CRT_VIGNETTE * r2 * r2).clamp(0.0, 1.0)
}

/// Um vértice da malha do tubo, independente do SDL: o app converte para
/// `sdl3::render::Vertex`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrtVertex {
    /// Posição em pixels na tela.
    pub pos: (f32, f32),
    /// Coordenada de textura (grade reta 0..1).
    pub uv: (f32, f32),
    /// Cinza da vinheta, multiplicado na cor da imagem.
    pub shade: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrtMesh {
    pub verts: Vec<CrtVertex>,
    pub indices: Vec<i32>,
    /// Chave do cache: (x, y, w, h, bits do warp).
    pub key: (i32, i32, u32, u32, u32),
}

/// A malha curva sobre o retângulo `(x, y, w, h)` da imagem do jogo: em 4:3
/// é o 960×720 centralizado, esticado é a tela toda. Mesma conta de
/// `build_crt_mesh` do SixteeN.
pub fn build_crt_mesh(dst: (i32, i32, u32, u32), warp: f32) -> CrtMesh {
    let n = CRT_GRID;
    let (ox, oy) = (dst.0 as f32, dst.1 as f32);
    let (dw, dh) = (dst.2 as f32, dst.3 as f32);

    let mut verts = Vec::with_capacity((n + 1) * (n + 1));
    for j in 0..=n {
        for i in 0..=n {
            let u = i as f32 / n as f32;
            let v = j as f32 / n as f32;
            let (cx, cy) = (u * 2.0 - 1.0, v * 2.0 - 1.0);
            let (dx, dy) = barrel(cx, cy, warp);
            verts.push(CrtVertex {
                pos: (ox + (dx * 0.5 + 0.5) * dw, oy + (dy * 0.5 + 0.5) * dh),
                uv: (u, v),
                shade: vignette(cx, cy),
            });
        }
    }

    let stride = (n + 1) as i32;
    let mut indices = Vec::with_capacity(n * n * 6);
    for j in 0..n as i32 {
        for i in 0..n as i32 {
            let a = j * stride + i;
            let b = a + 1;
            let c = a + stride;
            let d = c + 1;
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }

    CrtMesh {
        verts,
        indices,
        key: (dst.0, dst.1, dst.2, dst.3, warp.to_bits()),
    }
}

/// Scanlines leves, a força "light" do SixteeN.
pub const SCANLINES: f32 = 0.20;
/// Subdivisões por linha na textura das scanlines (o degradê da linha).
pub const SCAN_SUB: u32 = 8;

/// A força das scanlines com `ppl` pixels de tela por linha do jogo: perto
/// de 2 px por linha elas viram moiré, então somem aos poucos (como no
/// SixteeN). Em 720p com 224 linhas (SNES), ~60% da força.
pub fn scanline_strength(base: f32, ppl: f32) -> f32 {
    base * ((ppl - 2.0) / 2.0).clamp(0.0, 1.0)
}

/// O cinza (0..1) da textura de scanlines na subdivisão `sub` de uma
/// linha: claro no meio da linha, escuro na divisa, em cosseno suave.
pub fn scanline_shade(sub: u32, strength: f32) -> f32 {
    let t = (sub as f32 + 0.5) / SCAN_SUB as f32;
    // t = 0,5 é o meio da linha (o centro do pixel do jogo): sem escurecer;
    // t = 0 e 1 são a divisa com a vizinha: o mais escuro.
    1.0 - strength * (0.5 + 0.5 * (std::f32::consts::TAU * t).cos())
}

/// Largura da borda suavizada, em pixels de 720p (escala com a altura).
pub const EDGE_FEATHER_PX: f32 = 2.5;

/// Um vértice da faixa da borda: posição e opacidade do preto.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FeatherVertex {
    pub pos: (f32, f32),
    pub alpha: f32,
}

/// A faixa que suaviza a borda curva: um anel fino colado por dentro do
/// contorno da malha, preto opaco na borda e transparente `width` pixels
/// para dentro. A borda de triângulo não tem anti-aliasing; com a faixa por
/// cima, o degrau do pixel fica preto sobre preto e o que se vê é um
/// degradê.
pub fn edge_feather(mesh: &CrtMesh, width: f32) -> (Vec<FeatherVertex>, Vec<i32>) {
    let n = CRT_GRID;
    let at = |i: usize, j: usize| mesh.verts[j * (n + 1) + i].pos;
    // O contorno em volta, sem repetir os cantos.
    let mut ring = Vec::with_capacity(4 * n);
    ring.extend((0..n).map(|i| at(i, 0)));
    ring.extend((0..n).map(|j| at(n, j)));
    ring.extend((0..n).map(|i| at(n - i, n)));
    ring.extend((0..n).map(|j| at(0, n - j)));

    let (x0, y0, w, h) = (mesh.key.0 as f32, mesh.key.1 as f32, mesh.key.2 as f32, mesh.key.3 as f32);
    let center = (x0 + w / 2.0, y0 + h / 2.0);
    let mut verts = Vec::with_capacity(ring.len() * 2);
    for &(px, py) in &ring {
        let (dx, dy) = (center.0 - px, center.1 - py);
        let len = (dx * dx + dy * dy).sqrt().max(1e-3);
        verts.push(FeatherVertex { pos: (px, py), alpha: 1.0 });
        verts.push(FeatherVertex { pos: (px + dx / len * width, py + dy / len * width), alpha: 0.0 });
    }
    let m = ring.len() as i32;
    let mut idx = Vec::with_capacity(ring.len() * 6);
    for k in 0..m {
        let (o0, i0) = (2 * k, 2 * k + 1);
        let (o1, i1) = (2 * ((k + 1) % m), 2 * ((k + 1) % m) + 1);
        idx.extend_from_slice(&[o0, i0, o1, o1, i0, i1]);
    }
    (verts, idx)
}

/// A opacidade do brilho do vidro no ponto `(u, v)` (0..1) da tela, igual a
/// `build_glass_sheen` do SixteeN: mancha difusa no alto à esquerda, faixa
/// diagonal fina e um aro claro rente à borda curva. A cor é
/// (0,96; 0,98; 1,0).
pub fn glass_sheen_alpha(u: f32, v: f32) -> f32 {
    let (cx, cy) = (u * 2.0 - 1.0, v * 2.0 - 1.0);
    let (mx, my) = ((u - 0.22) / 0.30, (v - 0.20) / 0.26);
    let blob = (-(mx * mx + my * my)).exp() * 0.10;
    let d = (u + v - 0.62) / 0.07;
    let streak = (-(d * d)).exp() * 0.02 * (1.0 - v).clamp(0.0, 1.0);
    let edge = cx.abs().max(cy.abs());
    let rim = ((edge - 0.90) / 0.10).clamp(0.0, 1.0).powi(2) * 0.05;
    (blob + streak + rim).min(0.20)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scanlines_fade_near_two_pixels_and_shade_the_seam() {
        assert_eq!(scanline_strength(SCANLINES, 2.0), 0.0);
        assert!((scanline_strength(SCANLINES, 720.0 / 224.0) - 0.20 * 0.607).abs() < 0.01);
        assert_eq!(scanline_strength(SCANLINES, 6.0), SCANLINES);
        // Escuro na divisa (bordas da linha), claro no meio.
        let edge = scanline_shade(0, 0.2);
        let mid = scanline_shade(SCAN_SUB / 2, 0.2);
        assert!(mid > edge);
        assert!(mid > 0.98 && edge > 0.79);
    }

    #[test]
    fn feather_rings_the_edge_inside() {
        let m = build_crt_mesh((160, 0, 960, 720), CRT_WARP);
        let (v, idx) = edge_feather(&m, 2.5);
        assert_eq!(v.len(), 2 * 4 * CRT_GRID);
        assert_eq!(idx.len(), 6 * 4 * CRT_GRID);
        // A borda de cima no meio: opaca na borda, transparente 2,5 px abaixo.
        let top = &v[2 * (CRT_GRID / 2)..2 * (CRT_GRID / 2) + 2];
        assert_eq!(top[0].alpha, 1.0);
        assert_eq!(top[1].alpha, 0.0);
        assert!((top[1].pos.1 - top[0].pos.1 - 2.5).abs() < 0.01);
        // O anel fecha: o último quad liga no primeiro vértice.
        assert_eq!(idx[idx.len() - 1], 1);
    }

    #[test]
    fn corners_pull_in_mid_edges_stay() {
        // Meio da borda: não se mexe.
        assert_eq!(barrel(1.0, 0.0, CRT_WARP), (1.0, 0.0));
        assert_eq!(barrel(0.0, -1.0, CRT_WARP), (0.0, -1.0));
        // Canto: puxado para dentro nos dois eixos, é o canto arredondado.
        let (x, y) = barrel(1.0, 1.0, CRT_WARP);
        assert!((x - 0.94).abs() < 1e-6 && (y - 0.94).abs() < 1e-6);
    }

    #[test]
    fn flat_glass_is_identity() {
        assert_eq!(barrel(0.7, -0.3, 0.0), (0.7, -0.3));
    }

    #[test]
    fn vignette_darkens_corners_only() {
        assert_eq!(vignette(0.0, 0.0), 1.0);
        assert!((vignette(1.0, 1.0) - (1.0 - CRT_VIGNETTE)).abs() < 1e-6);
        assert!(vignette(1.0, 0.0) > vignette(1.0, 1.0));
    }

    #[test]
    fn mesh_shape_matches_sixteen() {
        let m = build_crt_mesh((160, 0, 960, 720), CRT_WARP);
        assert_eq!(m.verts.len(), 33 * 33);
        assert_eq!(m.indices.len(), 32 * 32 * 6);
        // Canto superior esquerdo: 3% para dentro em cada eixo
        // (warp 0,06 sobre a meia largura).
        let c = m.verts[0];
        assert!((c.pos.0 - (160.0 + 0.03 * 960.0)).abs() < 1e-3);
        assert!((c.pos.1 - 0.03 * 720.0).abs() < 1e-3);
        assert_eq!(c.uv, (0.0, 0.0));
        // Meio da borda de cima: colado no topo.
        let mid = m.verts[16];
        assert!((mid.pos.1 - 0.0).abs() < 1e-3);
    }

    #[test]
    fn sheen_is_subtle() {
        for (u, v) in [(0.22, 0.20), (0.5, 0.5), (0.0, 0.0), (1.0, 1.0)] {
            let a = glass_sheen_alpha(u, v);
            assert!((0.0..=0.20).contains(&a));
        }
        assert!(glass_sheen_alpha(0.22, 0.20) > glass_sheen_alpha(0.8, 0.8));
    }
}
