//! As caixas por cima do jogo, numa camada transparente de 1280×720: a
//! confirmação de sair (L+R+START+SELECT), a pergunta do cartão retirado
//! (Zaparoo), as duas com o mesmo desenho, e o aviso do reset.

use sdl3::pixels::Color;

use crate::paint::{pal, Align, Painter};

const W: f32 = 1280.0;

/// Pastilha (retângulo com pontas redondas) com o texto no meio.
#[allow(clippy::too_many_arguments)]
fn pill(p: &mut Painter, x: f32, y: f32, w: f32, h: f32, fill: Color, text: &str, ink: Color) {
    let r = h / 2.0;
    p.fill(x + r, y, w - h, h, fill);
    p.circle(x + r, y + r, r, fill);
    p.circle(x + w - r, y + r, r, fill);
    p.text(text, 22.0, x + w / 2.0, y + (h - 28.0) / 2.0, ink, Align::Center);
}

/// O fundo escurecido e a caixa com título e subtítulo. Devolve o topo e a
/// altura da caixa.
fn boxed(p: &mut Painter, title: &str, sub: &str) -> (f32, f32) {
    p.fill(0.0, 0.0, W, 720.0, Color::RGBA(0, 0, 0, 140));
    let (bw, bh) = (560.0, 250.0);
    let (bx, by) = ((W - bw) / 2.0, (720.0 - bh) / 2.0);
    p.fill(bx - 2.0, by - 2.0, bw + 4.0, bh + 4.0, pal::DARK());
    p.fill(bx, by, bw, bh, pal::INK());
    p.fill(bx, by, bw, 4.0, pal::PURPLE());
    p.text(title, 34.0, W / 2.0, by + 36.0, pal::WHITE(), Align::Center);
    p.text(sub, 20.0, W / 2.0, by + 88.0, pal::GREY(), Align::Center);
    (by, bh)
}

/// A caixa "Sair do jogo?" no meio da tela, com Continuar e Sair. `exit`:
/// o botão escolhido é "Sair".
pub fn draw(p: &mut Painter, exit: bool) {
    let (by, bh) = boxed(p, "Sair do jogo?", "O progresso salvo no jogo fica guardado.");
    let (w, h, gap) = (220.0, 54.0, 24.0);
    let x0 = W / 2.0 - w - gap / 2.0;
    let y = by + 140.0;
    let (on, off) = (pal::PURPLE(), pal::SEL());
    pill(p, x0, y, w, h, if exit { off } else { on }, "Continuar", pal::WHITE());
    pill(p, x0 + w + gap, y, w, h, if exit { on } else { off }, "Sair", pal::WHITE());
    p.text("direcional escolhe   ·   A confirma   ·   B continua", 16.0, W / 2.0, by + bh - 34.0, pal::DARK(), Align::Center);
}

/// O cartão saiu do leitor: o jogo para e pergunta se fecha. Um botão só
/// (A fecha); para continuar, o cartão volta ao leitor.
pub fn draw_card_out(p: &mut Painter) {
    let (by, bh) = boxed(p, "Deseja fechar o jogo?", "Para continuar, reinsira o cartão.");
    let (w, h) = (260.0, 54.0);
    pill(p, (W - w) / 2.0, by + 140.0, w, h, pal::PURPLE(), "Fechar o jogo", pal::WHITE());
    p.text("A fecha   ·   o cartão de volta continua", 16.0, W / 2.0, by + bh - 34.0, pal::DARK(), Align::Center);
}

/// Um aviso curto no alto da tela, por cima do jogo rodando (ex. "Jogo
/// reiniciado"), na mesma pastilha das caixas.
pub fn draw_toast(p: &mut Painter, text: &str) {
    let w = p.assets.measure(text, 22.0) + 64.0;
    pill(p, (W - w) / 2.0, 36.0, w, 50.0, pal::INK(), text, pal::WHITE());
    p.fill((W - w) / 2.0 + 25.0, 36.0, w - 50.0, 3.0, pal::PURPLE());
}

/// Os contadores do RetroAchievements (leaderboard em andamento, desafio
/// armado, progresso), um por linha, empilhados no canto de baixo à esquerda.
pub fn draw_trackers(p: &mut Painter, lines: &[String]) {
    let h = 40.0;
    let mut y = 720.0 - 28.0 - h;
    for line in lines.iter().rev().take(4) {
        let w = p.assets.measure(line, 22.0) + 44.0;
        pill(p, 24.0, y, w, h, Color::RGBA(20, 18, 28, 210), line, pal::WHITE());
        y -= h + 8.0;
    }
}
