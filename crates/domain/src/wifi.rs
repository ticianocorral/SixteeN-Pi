//! A lista de redes Wi-Fi como o `nmcli` devolve (`retroplay-net scan`):
//! `nmcli -t -f IN-USE,SSID,SIGNAL,SECURITY dev wifi list`. No modo `-t`, o
//! `:` dentro de um campo vem como `\:` e a barra como `\\`.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Network {
    pub ssid: String,
    /// 0 a 100.
    pub signal: u8,
    /// Pede senha (WPA/WPA2/WPA3). Rede aberta conecta direto.
    pub secure: bool,
    /// A rede em que o Pi está agora.
    pub active: bool,
}

impl Network {
    /// 0 a 4 tracinhos de sinal.
    pub fn bars(&self) -> u8 {
        match self.signal {
            0..=19 => 0,
            20..=39 => 1,
            40..=59 => 2,
            60..=79 => 3,
            _ => 4,
        }
    }
}

/// Separa uma linha do `nmcli -t` nos `:` que não estão escapados.
fn fields(line: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                if let Some(n) = chars.next() {
                    out.last_mut().unwrap().push(n);
                }
            }
            ':' => out.push(String::new()),
            c => out.last_mut().unwrap().push(c),
        }
    }
    out
}

/// Lê a saída do scan: sem redes ocultas (SSID vazio), uma linha por nome
/// (a de sinal mais forte), a rede atual primeiro e depois pelo sinal.
pub fn parse_scan(text: &str) -> Vec<Network> {
    let mut nets: Vec<Network> = Vec::new();
    for line in text.lines() {
        let f = fields(line.trim_end_matches('\r'));
        if f.len() < 4 || f[1].is_empty() {
            continue;
        }
        let security = f[3].trim();
        let net = Network {
            ssid: f[1].clone(),
            signal: f[2].trim().parse::<u8>().unwrap_or(0).min(100),
            secure: !security.is_empty() && security != "--",
            active: f[0].trim() == "*",
        };
        match nets.iter_mut().find(|n| n.ssid == net.ssid) {
            Some(old) => {
                old.active |= net.active;
                old.signal = old.signal.max(net.signal);
                old.secure |= net.secure;
            }
            None => nets.push(net),
        }
    }
    nets.sort_by(|a, b| b.active.cmp(&a.active).then(b.signal.cmp(&a.signal)).then(a.ssid.cmp(&b.ssid)));
    nets
}

/// Senha WPA: de 8 a 63 caracteres.
pub fn psk_ok(psk: &str) -> bool {
    (8..=63).contains(&psk.chars().count())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_escapes_dedupes_and_sorts() {
        let out = "\
 :Vizinho:40:WPA2
*:Casa:72:WPA2
 :Casa:80:WPA2 WPA3
 ::90:WPA2
 :Café\\: 2\\\\4G:55:--
 :Vizinho:65:WPA2
";
        let n = parse_scan(out);
        assert_eq!(n.len(), 3);
        assert_eq!(n[0], Network { ssid: "Casa".into(), signal: 80, secure: true, active: true });
        assert_eq!(n[1].ssid, "Vizinho");
        assert_eq!(n[1].signal, 65);
        assert_eq!(n[2], Network { ssid: "Café: 2\\4G".into(), signal: 55, secure: false, active: false });
        assert_eq!(n[0].bars(), 4);
        assert_eq!(n[2].bars(), 2);
    }

    #[test]
    fn psk_length() {
        assert!(!psk_ok("1234567"));
        assert!(psk_ok("12345678"));
        assert!(!psk_ok(&"x".repeat(64)));
    }
}
