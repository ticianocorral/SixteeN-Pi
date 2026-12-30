//! A tensão da fonte do Pi. O firmware avisa quando ela cai abaixo de
//! ~4,63 V (e aí baixa a CPU para 600 MHz); o kernel mostra o aviso no
//! hwmon `rpi_volt`. O que derruba a tensão é o pico de corrente de vários
//! núcleos trabalhando juntos, então o trabalho de fundo (as miniaturas)
//! pergunta aqui antes de cada peça e se encolhe enquanto a fonte se
//! recupera. Fora do Pi, nunca há aviso.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Depois de um aviso, por quanto tempo o trabalho de fundo segue devagar:
/// sem isto ele voltaria com tudo assim que a tensão subisse, e cairia de novo.
const HOLD: Duration = Duration::from_secs(20);

/// O arquivo do aviso ("1" = tensão baixa agora) dentro de `root`.
fn find_alarm(root: &Path) -> Option<PathBuf> {
    std::fs::read_dir(root).ok()?.flatten().map(|e| e.path()).find_map(|dir| {
        let name = std::fs::read_to_string(dir.join("name")).ok()?;
        (name.trim() == "rpi_volt").then(|| dir.join("in0_lcrit_alarm"))
    })
}

/// A tensão está baixa neste instante? `None` fora do Pi.
pub fn undervolt_now() -> Option<bool> {
    static ALARM: OnceLock<Option<PathBuf>> = OnceLock::new();
    let path = ALARM.get_or_init(|| find_alarm(Path::new("/sys/class/hwmon"))).as_ref()?;
    Some(std::fs::read_to_string(path).ok()?.trim() == "1")
}

/// Houve aviso agora ou nos últimos `HOLD`?
pub fn strained() -> bool {
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    let low = undervolt_now() == Some(true);
    let Ok(mut last) = LAST.lock() else {
        return low;
    };
    let was = last.is_some_and(|t| t.elapsed() < HOLD);
    if low {
        if !was {
            log::warn!("tensão da fonte baixa: o trabalho de fundo vai mais devagar");
        }
        *last = Some(Instant::now());
    }
    low || was
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_voltage_alarm_by_name() {
        let root = std::env::temp_dir().join(format!("retroplay-hwmon-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for (dir, name) in [("hwmon0", "cpu_thermal\n"), ("hwmon1", "rpi_volt\n")] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
            std::fs::write(root.join(dir).join("name"), name).unwrap();
        }
        assert_eq!(find_alarm(&root), Some(root.join("hwmon1/in0_lcrit_alarm")));
        std::fs::remove_dir_all(root.join("hwmon1")).unwrap();
        assert_eq!(find_alarm(&root), None);
        let _ = std::fs::remove_dir_all(&root);
    }
}
