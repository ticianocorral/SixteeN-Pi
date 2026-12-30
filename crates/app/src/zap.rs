//! O Zaparoo dentro do app. Duas fontes, numa thread cada:
//!
//! - a API local do Zaparoo Core (`ws://127.0.0.1:7497/api/v0.1`): cartão
//!   encostou (`tokens.added`) ou saiu (`tokens.removed`). Se o Core não
//!   estiver rodando, tenta de novo a cada 3 s, sem barulho;
//! - o socket do `retroplay-ctl` (`~/retroplay/ctl.sock`): o launcher custom
//!   do Core entrega "liga este jogo".
//!
//! Tudo vira `SlotAction` pelo `Slot` do domínio (regra dos 3 s, pergunta
//! de fechar, troca de cartão), e o app só executa.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, Context, Result};
use retroplay_domain::zaparoo::{LaunchRequest, ZapEvent, API_URL};
use retroplay_domain::{Console, Slot, SlotAction};

/// O que chega das threads.
pub enum ZapIn {
    Event(ZapEvent),
    Launch(LaunchRequest),
    /// A API do Core conectou (`true`) ou caiu (`false`).
    Online(bool),
}

/// Onde o app escuta o `retroplay-ctl`: `~/retroplay/ctl.sock`, ou
/// `RETROPLAY_SOCK` (socket Unix tem limite de ~100 caracteres no caminho).
pub fn socket_path() -> PathBuf {
    if let Some(p) = std::env::var_os("RETROPLAY_SOCK") {
        return PathBuf::from(p);
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    home.join("retroplay").join("ctl.sock")
}

pub struct Zap {
    rx: Receiver<ZapIn>,
    pub slot: Slot,
    t0: Instant,
    /// A API do Core está conectada.
    pub online: bool,
}

impl Zap {
    /// Liga as duas threads.
    pub fn start(sock: &Path) -> Zap {
        let (tx, rx) = channel();
        listen_ctl(sock, tx.clone());
        follow_api(API_URL.to_string(), tx);
        Zap { rx, slot: Slot::default(), t0: Instant::now(), online: false }
    }

    /// Sem threads: os testes mandam os eventos pelo `Sender`.
    #[cfg(test)]
    pub fn detached() -> (Zap, Sender<ZapIn>) {
        let (tx, rx) = channel();
        (Zap { rx, slot: Slot::default(), t0: Instant::now(), online: false }, tx)
    }

    pub fn ms(&self) -> u64 {
        self.t0.elapsed().as_millis() as u64
    }

    /// Passa o que chegou pelo slot e devolve o que fazer, na ordem.
    pub fn poll(&mut self) -> Vec<SlotAction> {
        let now = self.ms();
        let mut out = Vec::new();
        while let Ok(msg) = self.rx.try_recv() {
            let act = match msg {
                ZapIn::Event(ZapEvent::TokenAdded { uid, text }) => {
                    log::info!("cartão {uid} encostou ({text})");
                    self.slot.token_added(&uid, now)
                }
                ZapIn::Event(ZapEvent::TokenRemoved { .. }) => {
                    log::info!("cartão saiu");
                    self.slot.token_removed(now)
                }
                ZapIn::Event(ZapEvent::ReaderAdded) => {
                    log::info!("leitor NFC conectado");
                    SlotAction::Nothing
                }
                ZapIn::Event(ZapEvent::ReaderRemoved) => {
                    log::info!("leitor NFC desconectado");
                    SlotAction::Nothing
                }
                ZapIn::Launch(mut req) => {
                    // O cartão pode ter sido gravado com o .zip: abre o .sixt
                    // do mesmo jogo, como a lista, com a logo e o resto da arte.
                    req.path = retroplay_domain::sixt_twin(req.path);
                    log::info!("launcher: {} {}", req.console.zaparoo_id(), req.path.display());
                    self.slot.launch(req)
                }
                ZapIn::Online(on) => {
                    self.online = on;
                    SlotAction::Nothing
                }
            };
            if act != SlotAction::Nothing {
                out.push(act);
            }
        }
        let act = self.slot.tick(now);
        if act != SlotAction::Nothing {
            out.push(act);
        }
        out
    }

    /// O jogo acabou sem ser pelo cartão (atalho de sair, erro): o slot
    /// esvazia. Se o cartão ainda estiver no leitor, é preciso tirar e pôr
    /// de novo para jogar outra vez.
    pub fn game_closed(&mut self) {
        if matches!(self.slot, Slot::Playing { .. } | Slot::Removed { .. } | Slot::Confirming { .. }) {
            self.slot = Slot::Empty;
        }
    }
}

/// Escuta o `retroplay-ctl`: uma linha `launch\tSISTEMA\tcaminho` por
/// conexão, responde `ok`.
fn listen_ctl(sock: &Path, tx: Sender<ZapIn>) {
    let _ = std::fs::remove_file(sock);
    if let Some(dir) = sock.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let listener = match UnixListener::bind(sock) {
        Ok(l) => l,
        Err(e) => {
            log::warn!("retroplay-ctl: não deu para abrir {}: {e}", sock.display());
            return;
        }
    };
    log::info!("retroplay-ctl escutando em {}", sock.display());
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut line = String::new();
            let mut reader = BufReader::new(&stream);
            if reader.read_line(&mut line).is_err() {
                continue;
            }
            let reply = match LaunchRequest::parse_line(&line) {
                Some(req) => {
                    let _ = tx.send(ZapIn::Launch(req));
                    "ok\n"
                }
                None => "erro: pedido inválido\n",
            };
            let _ = (&stream).write_all(reply.as_bytes());
        }
    });
}

/// Segue a API do Core. Conecta, lê as notificações e, se cair, tenta de
/// novo a cada 3 s.
fn follow_api(url: String, tx: Sender<ZapIn>) {
    std::thread::spawn(move || {
        let mut warned = false;
        loop {
            match tungstenite::connect(url.as_str()) {
                Ok((mut ws, _)) => {
                    log::info!("Zaparoo Core conectado ({url})");
                    warned = false;
                    let _ = tx.send(ZapIn::Online(true));
                    loop {
                        match ws.read() {
                            Ok(tungstenite::Message::Text(t)) => {
                                if let Some(ev) = ZapEvent::parse(t.as_str()) {
                                    if tx.send(ZapIn::Event(ev)).is_err() {
                                        return;
                                    }
                                }
                            }
                            Ok(tungstenite::Message::Close(_)) | Err(_) => break,
                            Ok(_) => {}
                        }
                    }
                    log::info!("Zaparoo Core desconectou");
                    let _ = tx.send(ZapIn::Online(false));
                }
                Err(e) => {
                    if !warned {
                        log::info!("Zaparoo Core fora do ar ({e}); tentando a cada 3 s");
                        warned = true;
                    }
                }
            }
            std::thread::sleep(Duration::from_secs(3));
        }
    });
}

/// Avisa o Core que o jogo fechou (método `stop` da API), numa thread e sem
/// esperar. Sem isso o Core continua achando que o jogo está aberto e ignora
/// o mesmo cartão encostado de novo ("já está jogando"). Com o launcher em
/// `background` o Core não tem processo para matar: só limpa o estado.
pub fn tell_core_stopped() {
    tell_core_stopped_at(API_URL.to_string());
}

fn tell_core_stopped_at(url: String) -> std::thread::JoinHandle<bool> {
    std::thread::spawn(move || {
        let r = (|| -> Result<()> {
            let (mut ws, _) = tungstenite::connect(url.as_str())?;
            ws.send(tungstenite::Message::text(r#"{"jsonrpc":"2.0","id":"retroplay-stop","method":"stop"}"#))?;
            // A resposta vem com o mesmo id; notificações podem chegar antes.
            for _ in 0..8 {
                if let tungstenite::Message::Text(t) = ws.read()? {
                    if t.as_str().contains("\"retroplay-stop\"") {
                        let _ = ws.close(None);
                        return Ok(());
                    }
                }
            }
            bail!("sem resposta ao stop")
        })();
        match r {
            Ok(()) => {
                log::info!("Zaparoo Core avisado: jogo fechado");
                true
            }
            Err(e) => {
                log::info!("Zaparoo Core não recebeu o stop: {e}");
                false
            }
        }
    })
}

/// `retroplay-ctl launch <sistema> <caminho>`: o launcher custom do Core
/// chama isto; entrega o pedido ao app e sai.
pub fn ctl_main(args: &[String]) -> Result<()> {
    let [cmd, system, path] = args else {
        bail!("uso: retroplay-ctl launch <sistema> <caminho do jogo>");
    };
    if cmd != "launch" {
        bail!("comando desconhecido: {cmd}");
    }
    let console = Console::from_zaparoo_id(system).ok_or_else(|| anyhow!("sistema desconhecido: {system}"))?;
    let req = LaunchRequest { console, path: PathBuf::from(path) };
    let sock = socket_path();
    let mut stream =
        UnixStream::connect(&sock).with_context(|| format!("o SixteeN Pi não está rodando ({})", sock.display()))?;
    stream.set_read_timeout(Some(Duration::from_secs(3)))?;
    stream.write_all(req.to_line().as_bytes())?;
    let mut reply = String::new();
    BufReader::new(&stream).read_line(&mut reply)?;
    if reply.trim() != "ok" {
        bail!("o SixteeN Pi recusou: {}", reply.trim());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn smw() -> LaunchRequest {
        LaunchRequest { console: Console::Snes, path: PathBuf::from("/r/snes/smw.sfc") }
    }

    #[test]
    fn card_then_launcher_boots() {
        let (mut z, tx) = Zap::detached();
        tx.send(ZapIn::Event(ZapEvent::TokenAdded { uid: "A".into(), text: "@SNES/smw".into() })).unwrap();
        assert_eq!(z.poll(), vec![SlotAction::ShowInserting]);
        tx.send(ZapIn::Launch(smw())).unwrap();
        assert_eq!(z.poll(), vec![SlotAction::Boot { console: Console::Snes, game: PathBuf::from("/r/snes/smw.sfc") }]);
        tx.send(ZapIn::Online(true)).unwrap();
        assert!(z.poll().is_empty());
        assert!(z.online);
    }

    #[test]
    fn closing_by_combo_empties_the_slot() {
        let (mut z, tx) = Zap::detached();
        tx.send(ZapIn::Event(ZapEvent::TokenAdded { uid: "A".into(), text: String::new() })).unwrap();
        tx.send(ZapIn::Launch(smw())).unwrap();
        z.poll();
        z.game_closed();
        assert_eq!(z.slot, Slot::Empty);
        // Tirar o cartão depois não pergunta nada.
        tx.send(ZapIn::Event(ZapEvent::TokenRemoved { uid: None })).unwrap();
        assert!(z.poll().is_empty());
    }

    #[test]
    fn follows_the_core_api() {
        // Um Core de mentira: aceita a conexão e manda as notificações.
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("ws://{}/api/v0.1", server.local_addr().unwrap());
        std::thread::spawn(move || {
            let (stream, _) = server.accept().unwrap();
            let mut ws = tungstenite::accept(stream).unwrap();
            for msg in [
                r#"{"jsonrpc":"2.0","method":"tokens.added","params":{"type":"nfc","uid":"04AB","text":"@SNES/smw"}}"#,
                r#"{"jsonrpc":"2.0","method":"media.started","params":{"systemId":"SNES"}}"#,
                r#"{"jsonrpc":"2.0","method":"tokens.removed","params":null}"#,
            ] {
                ws.send(tungstenite::Message::text(msg)).unwrap();
            }
            std::thread::sleep(Duration::from_millis(300));
        });
        let (tx, rx) = channel();
        follow_api(url, tx);
        let mut got = Vec::new();
        while got.len() < 3 {
            match rx.recv_timeout(Duration::from_secs(3)).expect("o cliente deveria receber") {
                ZapIn::Online(on) => got.push(format!("online {on}")),
                ZapIn::Event(ZapEvent::TokenAdded { uid, .. }) => got.push(format!("added {uid}")),
                ZapIn::Event(ZapEvent::TokenRemoved { .. }) => got.push("removed".into()),
                _ => {}
            }
        }
        assert_eq!(got, ["online true", "added 04AB", "removed"]);
    }

    #[test]
    fn tells_the_core_the_game_stopped() {
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("ws://{}/api/v0.1", server.local_addr().unwrap());
        let core = std::thread::spawn(move || {
            let (stream, _) = server.accept().unwrap();
            let mut ws = tungstenite::accept(stream).unwrap();
            let req = ws.read().unwrap().into_text().unwrap().to_string();
            ws.send(tungstenite::Message::text(r#"{"jsonrpc":"2.0","method":"media.stopped","params":{}}"#)).unwrap();
            ws.send(tungstenite::Message::text(r#"{"result":null,"jsonrpc":"2.0","id":"retroplay-stop"}"#)).unwrap();
            let _ = ws.read();
            req
        });
        assert!(tell_core_stopped_at(url).join().unwrap());
        let req = core.join().unwrap();
        assert!(req.contains(r#""method":"stop""#), "{req}");
    }

    #[test]
    fn ctl_socket_roundtrip() {
        let dir = std::env::temp_dir().join(format!("rp-ctl-{}", std::process::id()));
        let sock = dir.join("ctl.sock");
        let (tx, rx) = channel();
        listen_ctl(&sock, tx);
        let mut s = UnixStream::connect(&sock).unwrap();
        s.write_all(smw().to_line().as_bytes()).unwrap();
        let mut reply = String::new();
        BufReader::new(&s).read_line(&mut reply).unwrap();
        assert_eq!(reply, "ok\n");
        match rx.recv_timeout(Duration::from_secs(2)).unwrap() {
            ZapIn::Launch(r) => assert_eq!(r, smw()),
            _ => panic!("esperava o pedido de launch"),
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
