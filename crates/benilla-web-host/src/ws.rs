//! `GET /ws/{port}`: stranka si neumi otevrit obycejny socket TCP, takze klient v prohlizeci
//! otevre tento WebSocket a proxy jeho binarni ramce preposila na prihlasovaci (3724) nebo herni
//! (8085) server a zpet. Port se kontroluje proti pevnemu seznamu, jinak by proxy pustila klienta
//! na cokoli, co na pocitaci posloucha. Prevzato z wenilly (`wenilla-host/src/ws.rs`).
//!
//! Kdo smi most otevrit, hlida brana ([`crate::auth::gate`]): dotaz musi prijit ze stranky tohoto
//! serveru (`Origin`) a v rezimu s prihlasenim nest platne sezeni. Bezici spojeni pak sezeni drzi
//! nazivu ([`crate::auth::Hold`]), takze dlouha hra o prihlaseni neprijde.

use std::collections::HashMap;
use std::sync::Arc;

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Extension, Router};
use futures_util::{SinkExt, StreamExt};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::auth::{Auth, Granted};

#[derive(Clone)]
struct WsState {
    /// Port a pocitac, ktery proxy pro nej vytoci. Klice jsou zaroven seznam povolenych portu.
    upstreams: Arc<HashMap<u16, Arc<str>>>,
    auth: Arc<Auth>,
}

pub fn router(
    upstream: impl Into<Arc<str>>,
    allowed: impl IntoIterator<Item = u16>,
    auth: Arc<Auth>,
) -> Router {
    let upstream: Arc<str> = upstream.into();
    Router::new()
        .route("/ws/{port}", get(upgrade))
        .with_state(WsState {
            auth,
            upstreams: Arc::new(
                allowed
                    .into_iter()
                    .map(|p| (p, Arc::clone(&upstream)))
                    .collect(),
            ),
        })
}

/// Proxy vzdy vytoci nastaveny pocitac, nikdy adresu od klienta.
async fn upgrade(
    State(state): State<WsState>,
    Path(port): Path<u16>,
    granted: Option<Extension<Granted>>,
    ws: WebSocketUpgrade,
) -> Response {
    let Some(upstream) = state.upstreams.get(&port).cloned() else {
        return StatusCode::FORBIDDEN.into_response();
    };
    // S prihlasenim se spojeni zapocita k sezeni: drzi ho nazivu a jedno sezeni jich nema
    // neomezene.
    let hold = match &granted {
        Some(Extension(granted)) => match state.auth.hold(granted) {
            Some(hold) => Some(hold),
            None => return StatusCode::TOO_MANY_REQUESTS.into_response(),
        },
        None => None,
    };
    // Server se vytoci jeste pred prijetim WebSocketu. Kdyz neodpovi, klient dostane odmitnute
    // spojeni a ukaze, ze server neodpovida; jinak by se mu spojeni otevrelo a hned zase spadlo.
    let tcp = match TcpStream::connect((&*upstream, port)).await {
        Ok(tcp) => tcp,
        Err(e) => {
            eprintln!("ws: server {upstream}:{port} neodpovida: {e}");
            return StatusCode::BAD_GATEWAY.into_response();
        }
    };
    ws.on_upgrade(move |socket| async move {
        let _hold = hold;
        if let Err(e) = relay(socket, tcp).await {
            eprintln!("ws: spojeni na port {port} skoncilo: {e}");
        }
    })
}

/// Jedno spojeni na uz vytoceny server: prelevá bajty obema smery, dokud obe strany nezavrou. Jeden
/// precteny kus TCP je jeden binarni ramec a naopak. Kazdy smer konci sam a svuj konec preda
/// druhe strane (`join!`, ne `select!`), jinak by se klientovi nevratil zaviraci ramec.
async fn relay(ws: WebSocket, tcp: TcpStream) -> anyhow::Result<()> {
    tcp.set_nodelay(true)?;
    let (mut tcp_r, mut tcp_w) = tcp.into_split();
    let (mut ws_tx, mut ws_rx) = ws.split();

    let tcp_to_ws = async {
        let mut buf = [0u8; 65536];
        loop {
            match tcp_r.read(&mut buf).await {
                Ok(0) | Err(_) => {
                    if ws_tx.send(Message::Close(None)).await.is_err() {
                        let _ = ws_tx.flush().await;
                    }
                    break;
                }
                Ok(n) => {
                    if ws_tx
                        .send(Message::binary(buf[..n].to_vec()))
                        .await
                        .is_err()
                    {
                        break;
                    }
                }
            }
        }
    };

    let ws_to_tcp = async {
        loop {
            match ws_rx.next().await {
                Some(Ok(Message::Binary(data))) => {
                    if tcp_w.write_all(&data).await.is_err() {
                        break;
                    }
                }
                Some(Ok(Message::Text(text))) => {
                    if tcp_w.write_all(text.as_bytes()).await.is_err() {
                        break;
                    }
                }
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
                Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
            }
        }
        // Zavrit zapisovaci polovinu, at server vidi konec.
        let _ = tcp_w.shutdown().await;
    };

    tokio::join!(tcp_to_ws, ws_to_tcp);
    Ok(())
}
