//! O watchdog do systemd. O `retroplay.service` tem `WatchdogSec=30`: se o
//! app para de avisar que está vivo (GPU ou core travados, sem cair), o
//! systemd o reinicia. `ping()` é chamado a cada volta do laço de eventos
//! (`Session::poll`), então só manda de fato uma vez por segundo. Fora do
//! systemd (Mac, `shot`), não há `NOTIFY_SOCKET` e não faz nada.

use std::sync::Mutex;
use std::time::{Duration, Instant};

const EVERY: Duration = Duration::from_secs(1);

static LAST: Mutex<Option<Instant>> = Mutex::new(None);

/// Avisa o systemd que o app está vivo, no máximo uma vez por segundo.
pub fn ping() {
    let Some(addr) = std::env::var_os("NOTIFY_SOCKET") else {
        return;
    };
    let Ok(mut last) = LAST.lock() else {
        return;
    };
    let now = Instant::now();
    if last.is_some_and(|t| now.duration_since(t) < EVERY) {
        return;
    }
    *last = Some(now);
    send(&addr.to_string_lossy(), b"WATCHDOG=1");
}

#[cfg(target_os = "linux")]
fn send(addr: &str, msg: &[u8]) {
    use std::os::linux::net::SocketAddrExt;
    use std::os::unix::net::{SocketAddr, UnixDatagram};
    let Ok(sock) = UnixDatagram::unbound() else {
        return;
    };
    // "@nome" é um socket abstrato; senão, um caminho.
    let target = match addr.strip_prefix('@') {
        Some(name) => SocketAddr::from_abstract_name(name),
        None => SocketAddr::from_pathname(addr),
    };
    if let Ok(t) = target {
        let _ = sock.send_to_addr(msg, &t);
    }
}

#[cfg(not(target_os = "linux"))]
fn send(_addr: &str, _msg: &[u8]) {}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use std::os::unix::net::UnixDatagram;

    #[test]
    fn sends_watchdog_to_a_path_socket() {
        let path = std::env::temp_dir().join(format!("retroplay-wd-{}.sock", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let rx = UnixDatagram::bind(&path).unwrap();
        rx.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        send(path.to_str().unwrap(), b"WATCHDOG=1");
        let mut buf = [0u8; 32];
        let n = rx.recv(&mut buf).unwrap();
        assert_eq!(&buf[..n], b"WATCHDOG=1");
        let _ = std::fs::remove_file(&path);
    }
}
