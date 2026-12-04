//! Prijimani spojeni: kontrola adresy klienta a (s `--tls`) TLS, jeste nez se spojeni dostane k
//! HTTP.
//!
//! - Adresa mimo seznam [`Allow`] se zavre hned po prijeti: server stranky vydava data hry a neni
//!   verejny.
//! - Podani ruky TLS bezi pro kazde spojeni ve vlastni uloze s casovym limitem, takze pomaly
//!   nebo mlcici klient nezdrzi ostatni; soucasnych podani je nejvys [`MAX_HANDSHAKES`].
//! - Kdyz na port s HTTPS prijde obycejny dotaz HTTP (adresa napsana bez `https://`), dostane
//!   presmerovani na stejnou adresu s `https://` misto zavreneho spojeni.

use std::io;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::connect_info::Connected;
use axum::serve::IncomingStream;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, Semaphore};
use tokio_rustls::TlsAcceptor;

use crate::allow::Allow;

/// Cas na prvni bajt a na cele podani ruky TLS.
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);
/// Nejvic soucasne rozbehnutych podani ruky; dalsi spojeni se v tu chvili zavrou.
const MAX_HANDSHAKES: usize = 64;
/// Nejvetsi hlavicka obycejneho dotazu HTTP, ze ktere se cte `Host` pro presmerovani.
const MAX_PLAIN_HEAD: usize = 4096;

/// Adresa klienta, jak ji server videl pri prijeti spojeni.
#[derive(Clone, Copy, Debug)]
pub struct ClientAddr(pub SocketAddr);

/// Spojeni po kontrolach: obycejne TCP, nebo TLS nad nim.
pub trait Duplex: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Duplex for T {}
pub type Io = Box<dyn Duplex>;

/// Naslouchani pro `axum::serve`: vydava jen spojeni, ktera prosla kontrolou adresy a TLS.
pub struct Guarded {
    ready: mpsc::Receiver<(Io, ClientAddr)>,
    local: SocketAddr,
}

impl Guarded {
    /// Zacne prijimat spojeni na `listener`. S `tls` se nad kazdym spojenim nejdriv udela TLS.
    pub fn spawn(
        listener: TcpListener,
        tls: Option<TlsAcceptor>,
        allow: Arc<Allow>,
    ) -> io::Result<Self> {
        let local = listener.local_addr()?;
        let (tx, ready) = mpsc::channel(64);
        tokio::spawn(accept_loop(listener, tls, allow, tx));
        Ok(Self { ready, local })
    }
}

impl axum::serve::Listener for Guarded {
    type Io = Io;
    type Addr = ClientAddr;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        match self.ready.recv().await {
            Some(connection) => connection,
            // Uloha prijimani skoncila (jen pri padu); dalsi spojeni uz neprijdou.
            None => std::future::pending().await,
        }
    }

    fn local_addr(&self) -> io::Result<Self::Addr> {
        Ok(ClientAddr(self.local))
    }
}

impl Connected<IncomingStream<'_, Guarded>> for ClientAddr {
    fn connect_info(stream: IncomingStream<'_, Guarded>) -> Self {
        *stream.remote_addr()
    }
}

async fn accept_loop(
    listener: TcpListener,
    tls: Option<TlsAcceptor>,
    allow: Arc<Allow>,
    tx: mpsc::Sender<(Io, ClientAddr)>,
) {
    let handshakes = Arc::new(Semaphore::new(MAX_HANDSHAKES));
    // Odmitnute adresy se vypisuji, ale jedna a ta sama ne porad dokola.
    let mut last_refused = None;
    loop {
        let (tcp, peer) = match listener.accept().await {
            Ok(accepted) => accepted,
            Err(e) => {
                // Spojeni, ktere klient zavrel driv, nez ho server prijal, neni chyba serveru;
                // u vycerpanych prostredku chvili pockat, at smycka netoci naprazdno.
                if !matches!(
                    e.kind(),
                    io::ErrorKind::ConnectionAborted
                        | io::ErrorKind::ConnectionReset
                        | io::ErrorKind::ConnectionRefused
                ) {
                    eprintln!("{} sit: prijeti spojeni selhalo: {e}", crate::stamp());
                    tokio::time::sleep(Duration::from_millis(200)).await;
                }
                continue;
            }
        };
        if !allow.contains(peer.ip()) {
            if last_refused != Some(peer.ip()) {
                eprintln!(
                    "{} sit: spojeni z {} odmitnuto, adresa neni v povolenych sitich",
                    crate::stamp(),
                    peer.ip()
                );
                last_refused = Some(peer.ip());
            }
            continue;
        }
        let _ = tcp.set_nodelay(true);
        let Some(acceptor) = tls.clone() else {
            if tx.send((Box::new(tcp), ClientAddr(peer))).await.is_err() {
                return;
            }
            continue;
        };
        let Ok(permit) = Arc::clone(&handshakes).try_acquire_owned() else {
            continue;
        };
        let tx = tx.clone();
        tokio::spawn(async move {
            let _permit = permit;
            let secured = tokio::time::timeout(HANDSHAKE_TIMEOUT, secure(tcp, acceptor)).await;
            // Nepovedene podani ruky se nevypisuje: prohlizec ho prerusi pokazde, kdyz ukaze
            // varovani o certifikatu.
            if let Ok(Some(stream)) = secured {
                let _ = tx.send((stream, ClientAddr(peer))).await;
            }
        });
    }
}

/// TLS nad prijatym spojenim. Obycejny dotaz HTTP misto TLS dostane presmerovani a `None`.
async fn secure(mut tcp: TcpStream, acceptor: TlsAcceptor) -> Option<Io> {
    let mut first = [0u8; 1];
    if tcp.peek(&mut first).await.ok()? == 0 {
        return None;
    }
    // Zaznam TLS s podanim ruky zacina bajtem 0x16; dotaz HTTP pismenem metody.
    if first[0].is_ascii_uppercase() {
        redirect_plain(&mut tcp).await;
        return None;
    }
    let stream = acceptor.accept(tcp).await.ok()?;
    Some(Box::new(stream))
}

/// Hodnota hlavicky `Host` z hlavy dotazu, pokud vypada jako jmeno nebo adresa s portem.
fn plain_host(head: &str) -> Option<&str> {
    head.lines()
        .skip(1)
        .find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.trim()
                .eq_ignore_ascii_case("host")
                .then(|| value.trim())
        })
        .filter(|host| {
            !host.is_empty()
                && host.len() <= 255
                && host.bytes().all(|b| {
                    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b':' | b'[' | b']')
                })
        })
}

/// Odpoved na obycejny dotaz HTTP na portu s HTTPS.
fn plain_reply(head: &str) -> String {
    match plain_host(head) {
        Some(host) => format!(
            "HTTP/1.1 307 Temporary Redirect\r\nLocation: https://{host}/\r\n\
             Content-Length: 0\r\nConnection: close\r\n\r\n"
        ),
        None => {
            let body = "Tento server mluvi jen HTTPS: adresa musi zacinat https://\n";
            format!(
                "HTTP/1.1 400 Bad Request\r\nContent-Type: text/plain; charset=utf-8\r\n\
                 Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
        }
    }
}

async fn redirect_plain(tcp: &mut TcpStream) {
    let mut head = vec![0u8; MAX_PLAIN_HEAD];
    let mut len = 0;
    while len < head.len() && !head[..len].windows(4).any(|w| w == b"\r\n\r\n") {
        match tcp.read(&mut head[len..]).await {
            Ok(0) | Err(_) => break,
            Ok(n) => len += n,
        }
    }
    let reply = plain_reply(&String::from_utf8_lossy(&head[..len]));
    let _ = tcp.write_all(reply.as_bytes()).await;
    let _ = tcp.shutdown().await;
}

#[cfg(test)]
mod tests {
    use axum::serve::Listener;

    use super::*;

    async fn listener() -> (TcpListener, SocketAddr) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        (listener, addr)
    }

    #[tokio::test]
    async fn an_allowed_client_gets_through_and_keeps_its_address() {
        let (listener, addr) = listener().await;
        let mut guarded = Guarded::spawn(listener, None, Arc::new(Allow::private())).unwrap();
        let mut client = TcpStream::connect(addr).await.unwrap();
        let (mut io, ClientAddr(peer)) = guarded.accept().await;
        assert_eq!(peer, client.local_addr().unwrap());
        client.write_all(b"ahoj").await.unwrap();
        let mut got = [0u8; 4];
        io.read_exact(&mut got).await.unwrap();
        assert_eq!(&got, b"ahoj");
    }

    #[tokio::test]
    async fn a_client_outside_the_allowed_networks_is_dropped_before_anything_else() {
        let (listener, addr) = listener().await;
        let mut guarded = Guarded::spawn(listener, None, Arc::new(Allow::nobody())).unwrap();
        let mut client = TcpStream::connect(addr).await.unwrap();
        // Server spojeni zavre: klient precte konec (nebo chybu), zadna data.
        let mut got = [0u8; 16];
        let read = tokio::time::timeout(Duration::from_secs(5), client.read(&mut got))
            .await
            .expect("server spojeni nezavrel");
        assert!(matches!(read, Ok(0) | Err(_)), "{read:?}");
        // A k HTTP se spojeni nedostane.
        let passed = tokio::time::timeout(Duration::from_millis(300), guarded.accept()).await;
        assert!(passed.is_err());
    }

    #[tokio::test]
    async fn plain_http_on_the_tls_port_is_redirected_and_never_reaches_the_server() {
        let dir = std::env::temp_dir().join(format!(
            "benilla-web-host-test-listen-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let identity = crate::tls::identity(&dir, &["localhost".to_owned()], false).unwrap();
        let acceptor = TlsAcceptor::from(Arc::clone(&identity.config));
        let (listener, addr) = listener().await;
        let mut guarded =
            Guarded::spawn(listener, Some(acceptor), Arc::new(Allow::private())).unwrap();

        let mut client = TcpStream::connect(addr).await.unwrap();
        let request = format!("GET /data/x HTTP/1.1\r\nHost: {addr}\r\n\r\n");
        client.write_all(request.as_bytes()).await.unwrap();
        let mut reply = String::new();
        tokio::time::timeout(Duration::from_secs(5), client.read_to_string(&mut reply))
            .await
            .expect("server neodpovedel")
            .unwrap();
        assert!(reply.starts_with("HTTP/1.1 307 "), "{reply}");
        assert!(
            reply.contains(&format!("Location: https://{addr}/")),
            "{reply}"
        );

        // Bajty, ktere nejsou TLS ani HTTP: TLS odpovi nanejvys svym hlasenim o chybe a spojeni
        // ukonci. Odpoved HTTP na ne neprijde.
        let mut junk = TcpStream::connect(addr).await.unwrap();
        junk.write_all(&[0x00, 0x01, 0x02, 0x03]).await.unwrap();
        let mut got = Vec::new();
        let _ = tokio::time::timeout(Duration::from_secs(5), junk.read_to_end(&mut got))
            .await
            .expect("server spojeni nezavrel");
        assert!(!got.starts_with(b"HTTP/"), "{got:?}");

        let passed = tokio::time::timeout(Duration::from_millis(300), guarded.accept()).await;
        assert!(passed.is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_plain_request_is_sent_to_https_on_the_same_host() {
        let head = "GET /neco HTTP/1.1\r\nUser-Agent: x\r\nhost: 26.1.2.3:8443\r\n\r\n";
        assert_eq!(plain_host(head), Some("26.1.2.3:8443"));
        let reply = plain_reply(head);
        assert!(reply.starts_with("HTTP/1.1 307 "), "{reply}");
        assert!(
            reply.contains("\r\nLocation: https://26.1.2.3:8443/\r\n"),
            "{reply}"
        );
        assert_eq!(
            plain_host("GET / HTTP/1.1\r\nHost: [fd00::1]:8443\r\n\r\n"),
            Some("[fd00::1]:8443")
        );
    }

    #[test]
    fn a_host_that_could_break_the_reply_is_not_echoed() {
        for head in [
            "GET / HTTP/1.1\r\n\r\n",
            "GET / HTTP/1.1\r\nHost: \r\n\r\n",
            "GET / HTTP/1.1\r\nHost: a b\r\n\r\n",
            "GET / HTTP/1.1\r\nHost: evil/path?x\r\n\r\n",
            "GET / HTTP/1.1\r\nHost: a\u{0}b\r\n\r\n",
        ] {
            assert_eq!(plain_host(head), None, "{head:?}");
            let reply = plain_reply(head);
            assert!(reply.starts_with("HTTP/1.1 400 "), "{reply}");
            assert!(!reply.contains("Location"), "{reply}");
        }
    }
}
