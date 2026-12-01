//! Wi-Fi e SSH pelo `retroplay-net` (via `sudo -n`), numa thread: procurar
//! redes ou conectar leva segundos e a tela não pode parar. No Mac, finge
//! com redes de exemplo para dar para testar as telas.

use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;
use std::time::Duration;

use retroplay_domain::wifi::{parse_scan, Network};

const NET: &str = "/usr/local/bin/retroplay-net";

pub enum Job {
    /// `fresh`: procurar de novo (demora ~3 s) em vez da última lista.
    Scan { fresh: bool },
    Connect { ssid: String, psk: Option<String> },
    Ssh(bool),
    SshPassword(String),
    /// Ler o manifesto de atualização.
    UpdateCheck { url: String },
    /// Baixar e instalar a versão do manifesto.
    UpdateInstall(retroplay_domain::update::Manifest),
    /// Entrar no RetroAchievements (a senha só passa por aqui, não é
    /// gravada nem vai para o log).
    RaLogin { user: String, password: String },
}

pub enum Done {
    Scan(Vec<Network>),
    Connect(Result<String, String>),
    Ssh(Result<bool, String>),
    SshPassword(Result<(), String>),
    UpdateCheck(Result<retroplay_domain::update::Manifest, String>),
    UpdateInstall(Result<retroplay_domain::update::Version, String>),
    RaLogin(Result<crate::ra::Account, String>),
}

/// Redes de exemplo (Mac e capturas de tela).
pub fn sample() -> Vec<Network> {
    let n = |ssid: &str, signal, secure, active| Network { ssid: ssid.into(), signal, secure, active };
    vec![
        n("Casa", 82, true, true),
        n("Casa 5G", 64, true, false),
        n("Vizinho_2.4G", 47, true, false),
        n("Café da esquina", 31, false, false),
        n("NET_VIRTUA_88", 18, true, false),
    ]
}

/// Roda `retroplay-net args...` com `input` na entrada padrão.
fn net(args: &[&str], input: Option<&str>) -> Result<String, String> {
    let mut child = Command::new("sudo")
        .arg("-n")
        .arg(NET)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    if let Some(mut stdin) = child.stdin.take() {
        if let Some(s) = input {
            let _ = writeln!(stdin, "{s}");
        }
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if err.is_empty() { format!("retroplay-net {}: falhou", args[0]) } else { err })
    }
}

fn run(job: Job) -> Done {
    let fake = !cfg!(target_os = "linux");
    match job {
        Job::Scan { fresh } => {
            if fake {
                std::thread::sleep(Duration::from_millis(if fresh { 900 } else { 100 }));
                return Done::Scan(sample());
            }
            let arg = if fresh { "yes" } else { "no" };
            match net(&["scan", arg], None) {
                Ok(out) => Done::Scan(parse_scan(&out)),
                Err(e) => {
                    log::warn!("scan: {e}");
                    Done::Scan(Vec::new())
                }
            }
        }
        Job::Connect { ssid, psk } => {
            if fake {
                std::thread::sleep(Duration::from_millis(1500));
                return Done::Connect(Ok(ssid));
            }
            let r = net(&["connect", &ssid], Some(psk.as_deref().unwrap_or(""))).map(|_| ssid);
            Done::Connect(r)
        }
        Job::Ssh(on) => {
            if fake {
                return Done::Ssh(Ok(on));
            }
            Done::Ssh(net(&["ssh", if on { "on" } else { "off" }], None).map(|_| on))
        }
        Job::UpdateCheck { url } => Done::UpdateCheck(crate::updater::check(&url)),
        Job::UpdateInstall(m) => Done::UpdateInstall(crate::updater::install(&m)),
        Job::SshPassword(pw) => {
            if fake {
                return Done::SshPassword(Ok(()));
            }
            Done::SshPassword(net(&["ssh-password"], Some(&pw)).map(|_| ()))
        }
        // De verdade também no Mac: é só a API do RetroAchievements.
        Job::RaLogin { user, password } => Done::RaLogin(crate::ra::login(&user, &password)),
    }
}

/// Começa o trabalho numa thread; o resultado chega por `tx`.
pub fn spawn(job: Job, tx: Sender<Done>) {
    std::thread::spawn(move || {
        let _ = tx.send(run(job));
    });
}
