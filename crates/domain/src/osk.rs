//! O teclado na tela, para digitar senha com o controle: direcional anda,
//! A digita, B apaga, X troca minúsculas → maiúsculas → símbolos, START
//! termina. A última linha tem as teclas especiais.

/// As três camadas, quatro linhas de caracteres cada.
const LAYERS: [[&str; 4]; 3] = [
    ["1234567890", "qwertyuiop", "asdfghjkl-", "zxcvbnm_.@"],
    ["1234567890", "QWERTYUIOP", "ASDFGHJKL-", "ZXCVBNM_.@"],
    ["!?#$%&*()+", "=/:;'\"<>,~", "[]{}^`|\\ç", "áéíóúãõâêô"],
];

/// As teclas da última linha.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OskKey {
    Char(char),
    /// Troca a camada (aA#).
    Layer,
    Space,
    /// Mostra ou esconde o que foi digitado.
    Show,
    Delete,
    Done,
}

pub const SPECIAL: [OskKey; 5] = [OskKey::Layer, OskKey::Space, OskKey::Show, OskKey::Delete, OskKey::Done];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Osk {
    pub text: String,
    pub layer: usize,
    /// Linha (0..=4; 4 é a das especiais) e coluna.
    pub row: usize,
    pub col: usize,
    /// Mostrar o texto em vez de bolinhas.
    pub show: bool,
    pub max_len: usize,
}

impl Default for Osk {
    fn default() -> Self {
        Osk { text: String::new(), layer: 0, row: 1, col: 0, show: false, max_len: 63 }
    }
}

impl Osk {
    pub const ROWS: usize = 5;

    pub fn row_keys(&self, row: usize) -> Vec<OskKey> {
        if row == 4 {
            SPECIAL.to_vec()
        } else {
            LAYERS[self.layer][row].chars().map(OskKey::Char).collect()
        }
    }

    pub fn key(&self) -> OskKey {
        self.row_keys(self.row)[self.col]
    }

    /// Anda no teclado (dá a volta nas bordas). Entre linhas de tamanhos
    /// diferentes, mantém a posição proporcional.
    pub fn step(&mut self, dx: i32, dy: i32) {
        if dy != 0 {
            let from = self.row_keys(self.row).len();
            self.row = (self.row as i32 + dy).rem_euclid(Self::ROWS as i32) as usize;
            let to = self.row_keys(self.row).len();
            self.col = (self.col * to + to / 2) / from.max(1);
            self.col = self.col.min(to - 1);
        }
        if dx != 0 {
            let n = self.row_keys(self.row).len() as i32;
            self.col = (self.col as i32 + dx).rem_euclid(n) as usize;
        }
    }

    pub fn type_char(&mut self, c: char) {
        if self.text.chars().count() < self.max_len {
            self.text.push(c);
        }
    }

    pub fn delete(&mut self) {
        self.text.pop();
    }

    pub fn next_layer(&mut self) {
        self.layer = (self.layer + 1) % LAYERS.len();
        let n = self.row_keys(self.row).len();
        self.col = self.col.min(n - 1);
    }

    /// Aperta a tecla selecionada. `true` quando foi "ok".
    pub fn press(&mut self) -> bool {
        match self.key() {
            OskKey::Char(c) => self.type_char(c),
            OskKey::Layer => self.next_layer(),
            OskKey::Space => self.type_char(' '),
            OskKey::Show => self.show = !self.show,
            OskKey::Delete => self.delete(),
            OskKey::Done => return true,
        }
        false
    }

    /// O texto como aparece na tela: bolinhas, menos o último caractere
    /// (para conferir o que acabou de digitar), ou tudo se `show`.
    pub fn display(&self) -> String {
        if self.show {
            return self.text.clone();
        }
        let n = self.text.chars().count();
        let mut s: String = "•".repeat(n.saturating_sub(1));
        if let Some(c) = self.text.chars().last() {
            s.push(c);
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn types_moves_and_wraps() {
        let mut k = Osk::default();
        assert_eq!(k.key(), OskKey::Char('q'));
        k.press();
        k.step(1, 0);
        k.press();
        assert_eq!(k.text, "qw");
        k.step(-2, 0); // volta pela borda
        assert_eq!(k.key(), OskKey::Char('p'));
        k.step(0, -1);
        assert_eq!(k.key(), OskKey::Char('0'));
        k.step(0, -1); // de cima para as especiais
        assert_eq!(k.row, 4);
        assert_eq!(k.key(), OskKey::Done);
        assert!(k.press());
    }

    #[test]
    fn layers_space_delete_and_show() {
        let mut k = Osk::default();
        k.next_layer();
        k.press();
        assert_eq!(k.text, "Q");
        k.row = 4;
        k.col = 1;
        k.press(); // espaço
        k.next_layer();
        k.row = 0;
        k.col = 0;
        k.press();
        assert_eq!(k.text, "Q !");
        assert_eq!(k.display(), "••!");
        k.show = true;
        assert_eq!(k.display(), "Q !");
        k.delete();
        assert_eq!(k.text, "Q ");
    }

    #[test]
    fn max_len() {
        let mut k = Osk { max_len: 3, ..Osk::default() };
        for _ in 0..5 {
            k.press();
        }
        assert_eq!(k.text, "qqq");
    }
}
