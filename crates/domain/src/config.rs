//! `retroplay.cfg`: um arquivo `chave = valor` na partição de boot, editável pela
//! tela de opções, pela rede (SSH) ou tirando o cartão SD.

use std::fmt;

/// Como o jogo ocupa a tela de 1280×720.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AspectMode {
    /// 960×720 centralizado, barras pretas dos lados (padrão).
    #[default]
    FourThree,
    /// 960×720 encostado à esquerda; na barra da direita, o console com o
    /// cartucho (ou o CD) do jogo encaixado, parado.
    FourThreeConsole,
    /// 1280×720, a tela toda.
    Stretched,
}

impl AspectMode {
    pub fn as_str(self) -> &'static str {
        match self {
            AspectMode::FourThree => "4:3",
            AspectMode::FourThreeConsole => "4:3-console",
            AspectMode::Stretched => "stretched",
        }
    }

    /// O próximo na opção "Tela do jogo": 4:3 → 4:3 + console → esticada.
    pub fn toggled(self) -> Self {
        match self {
            AspectMode::FourThree => AspectMode::FourThreeConsole,
            AspectMode::FourThreeConsole => AspectMode::Stretched,
            AspectMode::Stretched => AspectMode::FourThree,
        }
    }
}

/// O visual das telas do sistema (o jogo não muda).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Theme {
    /// Grafite com os botões do SNES americano (padrão).
    #[default]
    Nineties,
    /// Anos 90 em CD: o PlayStation, com os símbolos dos botões.
    NinetiesCd,
    /// Preto e cinza do NES, botões vermelhos.
    Eighties,
    /// Preto quase puro, um só destaque azul-petróleo: para TV no escuro.
    Night,
}

impl Theme {
    pub fn as_str(self) -> &'static str {
        match self {
            Theme::Nineties => "90s",
            Theme::NinetiesCd => "90s-cd",
            Theme::Eighties => "80s",
            Theme::Night => "noite",
        }
    }

    /// O próximo na opção "Tema": anos 90 → anos 90 CD → anos 80 → noite →
    /// anos 90.
    pub fn next(self) -> Self {
        match self {
            Theme::Nineties => Theme::NinetiesCd,
            Theme::NinetiesCd => Theme::Eighties,
            Theme::Eighties => Theme::Night,
            Theme::Night => Theme::Nineties,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// Rede ligada: Wi-Fi, pasta de jogos (Samba) e SSH. Desligada, os três
    /// param.
    pub network: bool,
    pub aspect: AspectMode,
    /// Resolução de saída. 720p por padrão.
    pub width: u32,
    pub height: u32,
    /// Modo Zaparoo: sem lista de consoles nem de jogos. A tela inicial é
    /// "insira um cartucho" e o jogo só liga e desliga pelo cartão NFC.
    pub zaparoo_mode: bool,
    /// FPS e temperatura do Pi, pequeno no canto de cima durante o jogo.
    pub show_stats: bool,
    /// SSH ligado (só vale com a rede ligada). Usuário `retroplay`.
    pub ssh: bool,
    /// Curva do tubo (barril, cantos arredondados), só na imagem do jogo.
    /// Desligada, a imagem fica reta.
    pub curve: bool,
    /// Scanlines bem suaves por cima da imagem do jogo.
    pub scanlines: bool,
    pub theme: Theme,
    /// O manifesto de atualização (JSON, ver `update.rs`). Vazio = sem
    /// atualização pela rede.
    pub update_url: Option<String>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            network: true,
            aspect: AspectMode::FourThree,
            width: 1280,
            height: 720,
            zaparoo_mode: false,
            show_stats: false,
            ssh: true,
            curve: true,
            scanlines: true,
            theme: Theme::Nineties,
            update_url: None,
        }
    }
}

impl Config {
    /// L+R+START+SELECT só vale fora do modo Zaparoo: lá o jogo sai quando
    /// o cartão sai do leitor, como um cartucho.
    pub fn exit_combo_enabled(&self) -> bool {
        !self.zaparoo_mode
    }

    /// Lê o texto do `retroplay.cfg`. Linha desconhecida ou valor inválido é
    /// ignorado com um aviso no log, mantendo o padrão: o sistema sempre liga.
    pub fn parse(text: &str) -> Config {
        let mut cfg = Config::default();
        for (n, raw) in text.lines().enumerate() {
            let line = raw.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                log::warn!("[retroplay.cfg:{}] sem '=': {raw:?}", n + 1);
                continue;
            };
            let value = value.trim().trim_matches('"');
            match key.trim() {
                "network" => match value {
                    "on" | "true" | "1" => cfg.network = true,
                    "off" | "false" | "0" => cfg.network = false,
                    _ => log::warn!("[retroplay.cfg:{}] network = {value:?}: use on|off", n + 1),
                },
                "theme" => match value {
                    "90s" | "90" => cfg.theme = Theme::Nineties,
                    "90s-cd" | "90scd" | "cd" => cfg.theme = Theme::NinetiesCd,
                    "80s" | "80" => cfg.theme = Theme::Eighties,
                    "noite" | "night" => cfg.theme = Theme::Night,
                    _ => log::warn!("[retroplay.cfg:{}] theme = {value:?}: use 90s|90s-cd|80s|noite", n + 1),
                },
                "scanlines" => match value {
                    "on" | "true" | "1" => cfg.scanlines = true,
                    "off" | "false" | "0" => cfg.scanlines = false,
                    _ => log::warn!("[retroplay.cfg:{}] scanlines = {value:?}: use on|off", n + 1),
                },
                "update_url" => cfg.update_url = (!value.is_empty()).then(|| value.to_string()),
                "crt_curve" => match value {
                    "on" | "true" | "1" => cfg.curve = true,
                    "off" | "false" | "0" => cfg.curve = false,
                    _ => log::warn!("[retroplay.cfg:{}] crt_curve = {value:?}: use on|off", n + 1),
                },
                "ssh" => match value {
                    "on" | "true" | "1" => cfg.ssh = true,
                    "off" | "false" | "0" => cfg.ssh = false,
                    _ => log::warn!("[retroplay.cfg:{}] ssh = {value:?}: use on|off", n + 1),
                },
                "show_stats" => match value {
                    "on" | "true" | "1" => cfg.show_stats = true,
                    "off" | "false" | "0" => cfg.show_stats = false,
                    _ => log::warn!("[retroplay.cfg:{}] show_stats = {value:?}: use on|off", n + 1),
                },
                "zaparoo_mode" => match value {
                    "on" | "true" | "1" => cfg.zaparoo_mode = true,
                    "off" | "false" | "0" => cfg.zaparoo_mode = false,
                    _ => log::warn!("[retroplay.cfg:{}] zaparoo_mode = {value:?}: use on|off", n + 1),
                },
                "aspect" => match value {
                    "4:3" => cfg.aspect = AspectMode::FourThree,
                    "4:3-console" => cfg.aspect = AspectMode::FourThreeConsole,
                    "stretched" => cfg.aspect = AspectMode::Stretched,
                    _ => log::warn!("[retroplay.cfg:{}] aspect = {value:?}: use 4:3|4:3-console|stretched", n + 1),
                },
                "resolution" => match value.split_once('x').and_then(|(w, h)| {
                    Some((w.trim().parse().ok()?, h.trim().parse().ok()?))
                }) {
                    Some((w, h)) if w > 0 && h > 0 => {
                        cfg.width = w;
                        cfg.height = h;
                    }
                    _ => log::warn!("[retroplay.cfg:{}] resolution = {value:?}: use 1280x720", n + 1),
                },
                other => log::warn!("[retroplay.cfg:{}] chave desconhecida {other:?}", n + 1),
            }
        }
        cfg
    }
}

impl fmt::Display for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "# SixteeN Pi — editável pela tela de opções, por SSH ou tirando o SD.")?;
        writeln!(f, "network = {}", if self.network { "on" } else { "off" })?;
        writeln!(f, "aspect = {}", self.aspect.as_str())?;
        writeln!(f, "resolution = {}x{}", self.width, self.height)?;
        writeln!(f, "zaparoo_mode = {}", if self.zaparoo_mode { "on" } else { "off" })?;
        writeln!(f, "show_stats = {}", if self.show_stats { "on" } else { "off" })?;
        writeln!(f, "ssh = {}", if self.ssh { "on" } else { "off" })?;
        writeln!(f, "crt_curve = {}", if self.curve { "on" } else { "off" })?;
        writeln!(f, "scanlines = {}", if self.scanlines { "on" } else { "off" })?;
        writeln!(f, "theme = {}", self.theme.as_str())?;
        match &self.update_url {
            Some(u) => writeln!(f, "update_url = {u}"),
            None => writeln!(f, "# update_url = http://.../manifest.json   (atualização pela rede)"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_720p_4x3_network_on() {
        let c = Config::default();
        assert!(c.network);
        assert_eq!(c.aspect, AspectMode::FourThree);
        assert_eq!((c.width, c.height), (1280, 720));
        assert!(!c.zaparoo_mode);
        assert!(c.exit_combo_enabled());
        assert_eq!(c.theme, Theme::Nineties);
    }

    #[test]
    fn theme_cycles_and_parses() {
        assert_eq!(Theme::Nineties.next(), Theme::NinetiesCd);
        assert_eq!(Theme::NinetiesCd.next(), Theme::Eighties);
        assert_eq!(Theme::Eighties.next(), Theme::Night);
        assert_eq!(Theme::Night.next(), Theme::Nineties);
        for t in [Theme::Nineties, Theme::NinetiesCd, Theme::Eighties, Theme::Night] {
            let c = Config { theme: t, ..Config::default() };
            assert_eq!(Config::parse(&c.to_string()).theme, t);
        }
    }

    #[test]
    fn zaparoo_mode_disables_exit_combo() {
        let c = Config::parse("zaparoo_mode = on\n");
        assert!(c.zaparoo_mode);
        assert!(!c.exit_combo_enabled());
    }

    #[test]
    fn roundtrip() {
        let c = Config {
            network: false,
            aspect: AspectMode::Stretched,
            width: 1920,
            height: 1080,
            zaparoo_mode: true,
            show_stats: true,
            ssh: false,
            curve: false,
            scanlines: false,
            theme: Theme::Eighties,
            update_url: Some("http://mac.local:8000/manifest.json".into()),
        };
        assert_eq!(Config::parse(&c.to_string()), c);
    }

    #[test]
    fn bad_values_keep_defaults() {
        let c = Config::parse("network = talvez\naspect=16:9\nfoo=bar\nlixo\n");
        assert_eq!(c, Config::default());
    }
}
