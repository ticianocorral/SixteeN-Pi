//! Integração com o Zaparoo Core (https://zaparoo.org), que roda no Pi como
//! serviço e cuida do leitor NFC, do ZapScript e dos mappings.
//!
//! O caminho de um cartão:
//! 1. O Core lê o cartão e avisa pela API local (`tokens.added`). O SixteeN Pi
//!    mostra o cartucho entrando.
//! 2. O Core resolve o ZapScript (`@SNES/Super Mario World`, um caminho,
//!    `**launch.random:SNES`...) e chama o launcher custom do SixteeN Pi, que
//!    entrega `launch <sistema> <caminho>` ao app pelo socket local.
//! 3. O cartão sai do leitor: o Core avisa (`tokens.removed`) e o SixteeN Pi
//!    cuida do resto (pergunta de fechar, ver `slot.rs`). O Core não controla
//!    um launcher `background`, então quem fecha o jogo é o SixteeN Pi.

use std::path::{Path, PathBuf};

use crate::Console;

/// API local do Core: JSON-RPC 2.0 por WebSocket. Do localhost não precisa
/// de pareamento nem chave, e funciona com a rede desligada.
pub const API_URL: &str = "ws://127.0.0.1:7497/api/v0.1";

impl Console {
    /// O ID de sistema do Zaparoo.
    pub fn zaparoo_id(self) -> &'static str {
        match self {
            Console::Nes => "NES",
            Console::Snes => "SNES",
            Console::Psx => "PSX",
            Console::Genesis => "Genesis",
            Console::Gb => "Gameboy",
        }
    }

    /// Aceita o ID e os apelidos do Zaparoo, sem diferenciar maiúsculas.
    pub fn from_zaparoo_id(id: &str) -> Option<Console> {
        match id.to_ascii_lowercase().as_str() {
            "nes" => Some(Console::Nes),
            "snes" | "supernintendo" => Some(Console::Snes),
            "psx" | "playstation" | "ps1" => Some(Console::Psx),
            "genesis" | "megadrive" => Some(Console::Genesis),
            "gameboy" | "gb" | "gbc" | "gameboycolor" => Some(Console::Gb),
            _ => None,
        }
    }
}

/// O que interessa ao SixteeN Pi nas notificações da API do Core.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ZapEvent {
    /// Cartão encostou no leitor.
    TokenAdded { uid: String, text: String },
    /// Cartão saiu do leitor. A doc não mostra o payload desse evento, então
    /// o `uid` é opcional.
    TokenRemoved { uid: Option<String> },
    ReaderAdded,
    ReaderRemoved,
}

impl ZapEvent {
    /// Lê uma mensagem JSON-RPC do WebSocket. Respostas e notificações que
    /// o SixteeN Pi não usa viram `None`.
    pub fn parse(json: &str) -> Option<ZapEvent> {
        let v: serde_json::Value = serde_json::from_str(json).ok()?;
        let params = v.get("params");
        let field = |k: &str| {
            params
                .and_then(|p| p.get(k))
                .and_then(|x| x.as_str())
                .map(str::to_string)
        };
        match v.get("method")?.as_str()? {
            "tokens.added" => Some(ZapEvent::TokenAdded {
                uid: field("uid").unwrap_or_default(),
                text: field("text").unwrap_or_default(),
            }),
            "tokens.removed" => Some(ZapEvent::TokenRemoved { uid: field("uid") }),
            "readers.added" => Some(ZapEvent::ReaderAdded),
            "readers.removed" => Some(ZapEvent::ReaderRemoved),
            _ => None,
        }
    }
}

/// O pedido que o launcher custom (`retroplay-ctl launch ...`) manda ao app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchRequest {
    pub console: Console,
    pub path: PathBuf,
}

impl LaunchRequest {
    /// Uma linha por pedido, campos separados por TAB (caminhos podem ter
    /// espaço, não TAB).
    pub fn to_line(&self) -> String {
        format!("launch\t{}\t{}\n", self.console.zaparoo_id(), self.path.display())
    }

    pub fn parse_line(line: &str) -> Option<LaunchRequest> {
        let mut parts = line.trim_end_matches(['\n', '\r']).splitn(3, '\t');
        if parts.next()? != "launch" {
            return None;
        }
        let console = Console::from_zaparoo_id(parts.next()?)?;
        let path = parts.next().filter(|p| !p.is_empty())?;
        Some(LaunchRequest {
            console,
            path: PathBuf::from(path),
        })
    }
}

fn toml_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Gera o `.toml` de launchers custom do Core: um por console, apontando
/// para a pasta de jogos do SixteeN Pi e chamando `retroplay-ctl`. `background` porque
/// o `retroplay-ctl` só entrega o pedido e sai; o jogo roda dentro do app.
pub fn launchers_toml(roms_root: &Path, ctl: &Path) -> String {
    let mut out = String::from(
        "# Gerado pelo SixteeN Pi. Cada console do SixteeN Pi vira um launcher do Zaparoo Core.\n",
    );
    for console in Console::ALL {
        let dir = roms_root.join(console.dir_name());
        let exts: Vec<String> = console
            .extensions()
            .iter()
            .map(|e| toml_str(&format!(".{e}")))
            .collect();
        // O `execute` roda sem shell: o Core separa programa e argumentos
        // respeitando aspas, então o caminho do jogo vai entre aspas.
        let execute = format!("{} launch [[system_id]] \"[[media_path]]\"", ctl.display());
        out.push_str(&format!(
            "\n[[launchers.custom]]\nid = {}\nsystem = {}\nmedia_dirs = [{}]\nfile_exts = [{}]\nlifecycle = \"background\"\nexecute = {}\n",
            // O id continua `RetroMachine<sistema>`, do nome antigo: o Core
            // guarda o launcher de cada jogo pelo id, e trocar quebraria os
            // cartões e o histórico dos Pis já instalados.
            toml_str(&format!("RetroMachine{}", console.zaparoo_id())),
            toml_str(console.zaparoo_id()),
            toml_str(&dir.display().to_string()),
            exts.join(", "),
            toml_str(&execute),
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_ids_and_aliases() {
        for c in Console::ALL {
            assert_eq!(Console::from_zaparoo_id(c.zaparoo_id()), Some(c));
        }
        assert_eq!(Console::from_zaparoo_id("MegaDrive"), Some(Console::Genesis));
        assert_eq!(Console::from_zaparoo_id("ps1"), Some(Console::Psx));
        assert_eq!(Console::from_zaparoo_id("SuperNintendo"), Some(Console::Snes));
        assert_eq!(Console::from_zaparoo_id("PS2"), None);
    }

    #[test]
    fn parses_token_events() {
        let added = r#"{"jsonrpc":"2.0","method":"tokens.added","params":{"type":"nfc","uid":"04E1234567890","text":"@SNES/Super Mario World"}}"#;
        assert_eq!(
            ZapEvent::parse(added),
            Some(ZapEvent::TokenAdded {
                uid: "04E1234567890".into(),
                text: "@SNES/Super Mario World".into()
            })
        );
        let removed = r#"{"jsonrpc":"2.0","method":"tokens.removed","params":{}}"#;
        assert_eq!(ZapEvent::parse(removed), Some(ZapEvent::TokenRemoved { uid: None }));
        let other = r#"{"jsonrpc":"2.0","method":"media.started","params":{"systemId":"NES"}}"#;
        assert_eq!(ZapEvent::parse(other), None);
        assert_eq!(ZapEvent::parse("lixo"), None);
    }

    #[test]
    fn launch_line_roundtrip_with_spaces() {
        let req = LaunchRequest {
            console: Console::Snes,
            path: PathBuf::from("/home/pi/jogos/snes/Super Mario World (USA).sfc"),
        };
        assert_eq!(LaunchRequest::parse_line(&req.to_line()), Some(req));
        assert_eq!(LaunchRequest::parse_line("launch\tPS2\t/x.iso"), None);
        assert_eq!(LaunchRequest::parse_line("launch\tSNES\t"), None);
    }

    #[test]
    fn launchers_toml_has_one_per_console() {
        let t = launchers_toml(Path::new("/home/pi/jogos"), Path::new("/usr/bin/retroplay-ctl"));
        assert_eq!(t.matches("[[launchers.custom]]").count(), 5);
        assert!(t.contains("id = \"RetroMachineSNES\""));
        assert!(t.contains("id = \"RetroMachineGameboy\""));
        assert!(t.contains("media_dirs = [\"/home/pi/jogos/gameboy\"]"));
        assert!(t.contains("media_dirs = [\"/home/pi/jogos/psx\"]"));
        assert!(t.contains("file_exts = [\".chd\", \".m3u\"]"));
        assert!(t.contains(r#"execute = "/usr/bin/retroplay-ctl launch [[system_id]] \"[[media_path]]\"""#));
    }
}
