//! A atualização pela rede: o sistema lê um manifesto JSON no endereço
//! `update_url` do `retroplay.cfg` e, se a versão for mais nova (semver),
//! baixa o pacote, confere o SHA-256 e troca o binário.
//!
//! ```json
//! {"version": "1.0.1",
//!  "url": "https://exemplo/retroplay-1.0.1-aarch64.tar.gz",
//!  "sha256": "9f86d08...",
//!  "notes": "Correções do Zaparoo."}
//! ```
//!
//! `scripts/release.sh` gera o pacote e o manifesto. `url` relativo vale a
//! partir do endereço do manifesto.

use std::cmp::Ordering;
use std::fmt;

/// Uma versão semver `MAJOR.MINOR.PATCH` (com "v" opcional; o que vier
/// depois de "-" ou "+" é pré-release/metadado e não entra na comparação
/// do núcleo, mas uma pré-release é mais velha que a versão final).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
    pub pre: Option<String>,
}

impl Version {
    pub fn parse(s: &str) -> Option<Version> {
        let s = s.trim().trim_start_matches('v');
        let s = s.split('+').next()?;
        let (core, pre) = match s.split_once('-') {
            Some((c, p)) => (c, Some(p.to_string())),
            None => (s, None),
        };
        let mut it = core.split('.');
        let v = Version {
            major: it.next()?.parse().ok()?,
            minor: it.next()?.parse().ok()?,
            patch: it.next()?.parse().ok()?,
            pre,
        };
        it.next().is_none().then_some(v)
    }
}

impl Ord for Version {
    fn cmp(&self, o: &Self) -> Ordering {
        (self.major, self.minor, self.patch).cmp(&(o.major, o.minor, o.patch)).then_with(|| {
            match (&self.pre, &o.pre) {
                (None, None) => Ordering::Equal,
                (None, Some(_)) => Ordering::Greater,
                (Some(_), None) => Ordering::Less,
                (Some(a), Some(b)) => a.cmp(b),
            }
        })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)?;
        if let Some(p) = &self.pre {
            write!(f, "-{p}")?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    pub version: Version,
    /// Endereço do pacote `.tar.gz` (absoluto, já resolvido).
    pub url: String,
    /// SHA-256 do pacote, em hexadecimal minúsculo.
    pub sha256: String,
    pub notes: Option<String>,
}

impl Manifest {
    /// Lê o JSON do manifesto; `base` é o endereço dele (para `url`
    /// relativo).
    pub fn parse(json: &str, base: &str) -> Result<Manifest, String> {
        let v: serde_json::Value = serde_json::from_str(json).map_err(|e| format!("manifesto inválido: {e}"))?;
        let field = |k: &str| v.get(k).and_then(|x| x.as_str()).map(str::to_string);
        let version = field("version")
            .and_then(|s| Version::parse(&s))
            .ok_or("manifesto sem \"version\" semver")?;
        let url = field("url").ok_or("manifesto sem \"url\"")?;
        let sha256 = field("sha256").map(|s| s.to_ascii_lowercase()).ok_or("manifesto sem \"sha256\"")?;
        if sha256.len() != 64 || !sha256.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err("sha256 do manifesto inválido".into());
        }
        let url = if url.contains("://") {
            url
        } else {
            match base.rsplit_once('/') {
                Some((dir, _)) => format!("{dir}/{}", url.trim_start_matches("./")),
                None => url,
            }
        };
        Ok(Manifest { version, url, sha256, notes: field("notes") })
    }

    /// Vale atualizar? Só para uma versão mais nova que a atual.
    pub fn is_newer_than(&self, current: &Version) -> bool {
        self.version > *current
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str) -> Version {
        Version::parse(s).unwrap()
    }

    #[test]
    fn semver_order() {
        assert!(v("1.0.1") > v("1.0.0"));
        assert!(v("1.10.0") > v("1.9.9"));
        assert!(v("2.0.0") > v("1.99.99"));
        assert!(v("1.0.0") > v("1.0.0-rc.1"));
        assert_eq!(v("v1.2.3"), v("1.2.3+build.5"));
        assert_eq!(v("1.2.3").to_string(), "1.2.3");
        assert!(Version::parse("1.2").is_none());
        assert!(Version::parse("1.2.3.4").is_none());
        assert!(Version::parse("um.dois.tres").is_none());
    }

    #[test]
    fn manifest_resolves_relative_urls() {
        let sha = "a".repeat(64);
        let json = format!(r#"{{"version":"1.0.1","url":"retroplay-1.0.1-aarch64.tar.gz","sha256":"{sha}"}}"#);
        let m = Manifest::parse(&json, "http://mac.local:8000/manifest.json").unwrap();
        assert_eq!(m.url, "http://mac.local:8000/retroplay-1.0.1-aarch64.tar.gz");
        assert!(m.is_newer_than(&v("1.0.0")));
        assert!(!m.is_newer_than(&v("1.0.1")));
        assert!(Manifest::parse(r#"{"version":"1.0","url":"x","sha256":"aa"}"#, "").is_err());
    }
}
