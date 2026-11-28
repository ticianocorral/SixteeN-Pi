//! A atualização pela rede (ver `retroplay_domain::update`): baixa o
//! manifesto, e, se o usuário pedir, o pacote. Confere o SHA-256, extrai e
//! troca o binário do sistema num passo só (`rename`), sem nunca deixar um
//! binário pela metade. Depois o serviço reinicia com a versão nova.

use std::path::{Path, PathBuf};
use std::process::Command;

use retroplay_domain::update::{Manifest, Version};

/// A versão que está rodando.
pub fn current() -> Version {
    Version::parse(env!("CARGO_PKG_VERSION")).expect("versão do Cargo.toml em semver")
}

fn run(cmd: &mut Command) -> Result<String, String> {
    let out = cmd.output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// Lê o manifesto em `url`.
pub fn check(url: &str) -> Result<Manifest, String> {
    let json = run(Command::new("curl").args(["-fsSL", "--max-time", "15", url]))
        .map_err(|e| format!("não deu para ler {url}: {e}"))?;
    Manifest::parse(&json, url)
}

/// SHA-256 de um arquivo, pelo `sha256sum` (Pi) ou `shasum -a 256` (Mac).
fn sha256(path: &Path) -> Result<String, String> {
    let out = run(Command::new("sha256sum").arg(path)).or_else(|_| run(Command::new("shasum").args(["-a", "256"]).arg(path)))?;
    out.split_whitespace().next().map(|s| s.to_ascii_lowercase()).ok_or_else(|| "sha256 vazio".into())
}

/// Confere o pacote, extrai e troca `exe` pelo `retroplay` de dentro dele.
pub fn install_from(pkg: &Path, sha: &str, exe: &Path) -> Result<(), String> {
    let got = sha256(pkg)?;
    if got != sha {
        return Err("o pacote baixado não confere (SHA-256)".into());
    }
    let work = pkg.with_extension("x");
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    run(Command::new("tar").arg("-xzf").arg(pkg).arg("-C").arg(&work))?;
    let bin = find_binary(&work).ok_or("o pacote não tem o binário retroplay")?;
    // Ao lado do atual e renomeia por cima: a troca é atômica.
    let new = exe.with_file_name("retroplay.new");
    std::fs::copy(&bin, &new).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&new, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    }
    std::fs::rename(&new, exe).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&work);
    Ok(())
}

fn find_binary(dir: &Path) -> Option<PathBuf> {
    for e in std::fs::read_dir(dir).ok()?.flatten() {
        let p = e.path();
        if p.is_dir() {
            if let Some(b) = find_binary(&p) {
                return Some(b);
            }
        } else if p.file_name().and_then(|n| n.to_str()) == Some("retroplay") {
            return Some(p);
        }
    }
    None
}

/// Baixa e instala a versão do manifesto. Só no Pi: no Mac, o binário é o
/// de desenvolvimento.
pub fn install(m: &Manifest) -> Result<Version, String> {
    if !cfg!(target_os = "linux") {
        return Err("a instalação só acontece no Pi".into());
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = exe.parent().ok_or("sem pasta do binário")?.join("update");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let pkg = dir.join("pacote.tar.gz");
    run(Command::new("curl").args(["-fsSL", "--max-time", "600", "-o"]).arg(&pkg).arg(&m.url))
        .map_err(|e| format!("não deu para baixar: {e}"))?;
    let r = install_from(&pkg, &m.sha256, &exe);
    let _ = std::fs::remove_file(&pkg);
    r.map(|_| m.version.clone())
}

/// Reinicia o serviço com o binário novo (sudo liberado só para isso).
pub fn restart() {
    if cfg!(target_os = "linux") {
        let _ = Command::new("sudo").args(["-n", "/usr/bin/systemctl", "restart", "retroplay.service"]).spawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installs_a_real_package_and_rejects_a_bad_hash() {
        let dir = std::env::temp_dir().join(format!("rp-upd-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src/pkg")).unwrap();
        std::fs::write(dir.join("src/pkg/retroplay"), b"binario novo").unwrap();
        let pkg = dir.join("p.tar.gz");
        run(Command::new("tar").arg("-czf").arg(&pkg).arg("-C").arg(dir.join("src")).arg("pkg")).unwrap();
        let exe = dir.join("retroplay");
        std::fs::write(&exe, b"binario velho").unwrap();

        assert!(install_from(&pkg, &"0".repeat(64), &exe).is_err());
        assert_eq!(std::fs::read(&exe).unwrap(), b"binario velho");

        let sha = sha256(&pkg).unwrap();
        install_from(&pkg, &sha, &exe).unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"binario novo");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn current_version_is_semver() {
        assert!(current() >= Version::parse("1.0.0").unwrap());
    }
}
