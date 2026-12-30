//! "Informações técnicas" (Opções): o que o Pi está fazendo agora. Lê o
//! `/proc` e o `/sys` do Linux; no Mac, o que não existir aparece como "—".

use std::path::Path;
use std::process::Command;

/// O que o sistema sabe e o arquivo não diz (renderer, IP, Wi-Fi...).
pub struct Live<'a> {
    pub renderer: &'a str,
    pub video_driver: &'a str,
    pub output: (u32, u32),
    pub address: Option<&'a str>,
    pub wifi: Option<&'a str>,
    pub zaparoo_online: bool,
    pub games: usize,
    pub dados: &'a Path,
    /// O estado da atualização, como a linha das Configurações mostra.
    pub update: String,
}

fn read(path: &str) -> Option<String> {
    std::fs::read_to_string(path).ok().map(|s| s.trim().trim_end_matches('\0').to_string()).filter(|s| !s.is_empty())
}

/// "1,2 GB" / "850 MB", em base 1024.
pub fn human_bytes(b: u64) -> String {
    let mb = b as f64 / (1024.0 * 1024.0);
    if mb >= 1024.0 {
        format!("{:.1} GB", mb / 1024.0).replace('.', ",")
    } else {
        format!("{mb:.0} MB")
    }
}

/// RAM: (total, disponível) em bytes, do `/proc/meminfo`.
pub fn parse_meminfo(text: &str) -> Option<(u64, u64)> {
    let kb = |key: &str| {
        text.lines()
            .find(|l| l.starts_with(key))
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|v| v.parse::<u64>().ok())
            .map(|v| v * 1024)
    };
    Some((kb("MemTotal:")?, kb("MemAvailable:")?))
}

/// Disco: (total, livre) em bytes, da saída de `df -kP <pasta>`.
pub fn parse_df(text: &str) -> Option<(u64, u64)> {
    let line = text.lines().nth(1)?;
    let f: Vec<&str> = line.split_whitespace().collect();
    let total = f.get(1)?.parse::<u64>().ok()? * 1024;
    let free = f.get(3)?.parse::<u64>().ok()? * 1024;
    Some((total, free))
}

/// "3 h 12 min" a partir dos segundos do `/proc/uptime`.
pub fn human_uptime(secs: u64) -> String {
    let (d, h, m) = (secs / 86_400, secs / 3600 % 24, secs / 60 % 60);
    match (d, h) {
        (0, 0) => format!("{m} min"),
        (0, _) => format!("{h} h {m} min"),
        _ => format!("{d} d {h} h"),
    }
}

fn os_name() -> Option<String> {
    let t = read("/etc/os-release")?;
    t.lines()
        .find_map(|l| l.strip_prefix("PRETTY_NAME="))
        .map(|v| v.trim_matches('"').to_string())
}

fn temp() -> Option<String> {
    let t: f32 = read("/sys/class/thermal/thermal_zone0/temp")?.parse().ok()?;
    Some(format!("{:.0} °C", t / 1000.0))
}

/// Frequência atual da CPU em MHz (no Pi, a do núcleo 0).
pub fn cpu_mhz() -> Option<u64> {
    let khz: u64 = read("/sys/devices/system/cpu/cpu0/cpufreq/scaling_cur_freq")?.parse().ok()?;
    Some(khz / 1000)
}

/// RAM disponível em bytes (`MemAvailable`).
pub fn mem_available() -> Option<u64> {
    read("/proc/meminfo").and_then(|t| parse_meminfo(&t)).map(|(_, avail)| avail)
}

fn cpu_freq() -> Option<String> {
    let khz: u64 = read("/sys/devices/system/cpu/cpu0/cpufreq/scaling_cur_freq")?.parse().ok()?;
    Some(format!("{} MHz", khz / 1000))
}

fn hostname() -> Option<String> {
    read("/etc/hostname").or_else(|| {
        let out = Command::new("hostname").output().ok()?;
        Some(String::from_utf8_lossy(&out.stdout).trim().to_string()).filter(|s| !s.is_empty())
    })
}

fn disk(dados: &Path) -> Option<String> {
    let out = Command::new("df").arg("-kP").arg(dados).output().ok()?;
    let (total, free) = parse_df(&String::from_utf8_lossy(&out.stdout))?;
    Some(format!("{} livres de {}", human_bytes(free), human_bytes(total)))
}

/// As linhas da tela, na ordem: (nome, valor).
pub fn collect(live: &Live) -> Vec<(String, String)> {
    let dash = || "—".to_string();
    let ram = read("/proc/meminfo").and_then(|t| parse_meminfo(&t)).map(|(total, avail)| {
        format!("{} livres de {}", human_bytes(avail), human_bytes(total))
    });
    let uptime = read("/proc/uptime")
        .and_then(|t| t.split_whitespace().next()?.split('.').next()?.parse::<u64>().ok())
        .map(human_uptime);
    let rows: Vec<(&str, Option<String>)> = vec![
        ("SixteeN Pi", Some(format!("v{}", env!("CARGO_PKG_VERSION")))),
        ("Atualização", Some(live.update.clone())),
        ("Placa", read("/proc/device-tree/model")),
        ("Sistema", os_name()),
        ("Kernel", read("/proc/sys/kernel/osrelease")),
        ("Temperatura", temp()),
        ("CPU", cpu_freq()),
        ("Fonte", crate::power::undervolt_now().map(|low| if low { "tensão baixa agora" } else { "tensão normal" }.to_string())),
        ("Memória", ram),
        ("Armazenamento", disk(live.dados)),
        ("Ligado há", uptime),
        ("Nome na rede", hostname().map(|h| if h.ends_with(".local") { h } else { format!("{h}.local") })),
        ("IP", live.address.map(str::to_string)),
        ("Wi-Fi", live.wifi.map(str::to_string)),
        ("Zaparoo", Some(if live.zaparoo_online { "conectado" } else { "desligado" }.to_string())),
        ("Vídeo", Some(format!("{} · {} · {}×{}", live.video_driver, live.renderer, live.output.0, live.output.1))),
        ("Jogos", Some(live.games.to_string())),
    ];
    rows.into_iter().map(|(k, v)| (k.to_string(), v.unwrap_or_else(dash))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_meminfo_df_and_formats() {
        let mem = "MemTotal:         921916 kB\nMemFree:  100 kB\nMemAvailable:     612340 kB\n";
        assert_eq!(parse_meminfo(mem), Some((921916 * 1024, 612340 * 1024)));
        let df = "Filesystem     1024-blocks    Used Available Capacity Mounted on\n/dev/root  29286100 3021284  25041000      11% /\n";
        assert_eq!(parse_df(df), Some((29286100 * 1024, 25041000 * 1024)));
        assert_eq!(human_bytes(921916 * 1024), "900 MB");
        assert_eq!(human_bytes(25041000 * 1024), "23,9 GB");
        assert_eq!(human_uptime(59), "0 min");
        assert_eq!(human_uptime(3 * 3600 + 12 * 60), "3 h 12 min");
        assert_eq!(human_uptime(2 * 86_400 + 5 * 3600), "2 d 5 h");
    }
}
