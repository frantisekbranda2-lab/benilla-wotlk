//! `/data`: soubory hry z retezce MPQ, na ktere se pta `Chain` klienta v prohlizeci
//! (`benilla-formats/src/chain_web.rs`):
//!
//! - `GET`/`HEAD /data/<jmeno>`: jeden soubor. Jmeno je cele zakodovane jako jedna cast adresy
//!   (`encodeURIComponent`), oddelovac v nem je `\`. Vydavaji se **surove** bajty z archivu;
//!   jazykovy sloupec DBC si prepisuje klient, stejne jako pri cteni z disku.
//! - `GET /data/__index`: `{"complete":bool,"names":[...]}`, jmena ze seznamu souboru archivu.
//!   `complete` je `false`: soubor mimo seznam muze existovat, klient se na nej zepta.
//! - `GET /data/__locale`: jazyk instalace (`folder`, `index`, `code`, `existing`).
//!
//! Vzor: wenilla (`wenilla-host/src/data.rs`).

use std::sync::{Arc, OnceLock};

use axum::body::Bytes;
use axum::extract::State;
use axum::http::{header, HeaderName, HeaderValue, Method, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use benilla_formats::Chain;
use tower_http::compression::predicate::{DefaultPredicate, NotForContentType, Predicate};
use tower_http::compression::CompressionLayer;
use tower_http::set_header::SetResponseHeaderLayer;

/// Retezec archivu a co se z nej pocita jednou. Sdili ho `/data` a zasoba ([`crate::zasoba`]).
pub struct Data {
    chain: Arc<Chain>,
    /// Seznam jmen jako hotovy JSON, sestaveny pri prvnim dotazu.
    index: OnceLock<Bytes>,
}

impl Data {
    pub fn new(chain: Arc<Chain>) -> Arc<Self> {
        Arc::new(Self {
            chain,
            index: OnceLock::new(),
        })
    }

    pub fn chain(&self) -> &Chain {
        &self.chain
    }

    /// Surove bajty souboru `name` (oddelovac `\`) z archivu, ktery v retezci vyhrava. Blokuje.
    pub fn read(&self, name: &str) -> anyhow::Result<Vec<u8>> {
        Ok(self.chain.archive_for(name)?.read_file(name)?)
    }

    /// Telo `/data/__index`. Prvni volani cte seznamy souboru vsech archivu a blokuje.
    pub fn index_json(&self) -> anyhow::Result<Bytes> {
        if let Some(built) = self.index.get() {
            return Ok(built.clone());
        }
        let entries = self.chain.list()?;
        let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
        let body = serde_json::json!({ "complete": false, "names": names });
        let built = Bytes::from(serde_json::to_vec(&body)?);
        // Dva soubezne prvni dotazy sestavi totez; zustane ten, ktery byl driv.
        Ok(self.index.get_or_init(|| built).clone())
    }

    /// Telo `/data/__locale`.
    pub fn locale_json(&self) -> String {
        let l = self.chain.locale();
        serde_json::json!({
            "folder": l.folder,
            "index": l.index,
            "code": l.code,
            "existing": l.existing,
        })
        .to_string()
    }
}

pub fn router(data: Arc<Data>) -> Router {
    Router::new()
        .route("/data/__index", get(index))
        .route("/data/__locale", get(locale))
        .route("/data/{*name}", get(file).head(file))
        // Komprese za behu; textury a hudba uz komprimovane jsou a vynechaji se.
        .layer(
            CompressionLayer::new().compress_when(
                DefaultPredicate::new()
                    .and(NotForContentType::IMAGES)
                    .and(NotForContentType::const_new("audio/mpeg")),
            ),
        )
        .layer(SetResponseHeaderLayer::overriding(
            HeaderName::from_static("cross-origin-resource-policy"),
            HeaderValue::from_static("same-origin"),
        ))
        .with_state(data)
}

/// Typ obsahu rika jen kompresi, co nema cenu balit; prohlizec ho necte.
fn content_type(name: &str) -> &'static str {
    let ext = name.rsplit('.').next().unwrap_or_default();
    if ext.eq_ignore_ascii_case("blp") {
        "image/x-blp"
    } else if ext.eq_ignore_ascii_case("mp3") {
        "audio/mpeg"
    } else {
        "application/octet-stream"
    }
}

/// Chyba cteni, ktera znamena "soubor v retezci neni" (chybi, nebo ho patch smazal).
fn is_missing(err: &anyhow::Error) -> bool {
    let msg = err.to_string();
    msg.contains("not in patch chain") || msg.contains("deleted from patch chain")
}

async fn file(method: Method, uri: Uri, State(data): State<Arc<Data>>) -> Response {
    let raw = uri.path().strip_prefix("/data/").unwrap_or("");
    let decoded = percent_encoding::percent_decode_str(raw).decode_utf8_lossy();
    let name = decoded.replace('/', "\\");
    let content_type = content_type(&name);
    let head = method == Method::HEAD;

    // Cteni z archivu blokuje; mimo vlakna behoveho prostredi, at jeden dotaz nezdrzi ostatni.
    let read = tokio::task::spawn_blocking(move || -> anyhow::Result<Vec<u8>> {
        if head {
            data.chain.archive_for(&name)?;
            return Ok(Vec::new());
        }
        data.read(&name)
    })
    .await;
    match read {
        Ok(Ok(bytes)) => (
            StatusCode::OK,
            [
                (header::CONTENT_TYPE, content_type),
                // Soubory hry se pod jednim jmenem nemeni; do sdilene cache nepatri.
                (header::CACHE_CONTROL, "private, max-age=31536000, immutable"),
            ],
            bytes,
        )
            .into_response(),
        Ok(Err(e)) if is_missing(&e) => StatusCode::NOT_FOUND.into_response(),
        Ok(Err(e)) => {
            eprintln!("data: cteni selhalo: {e:#}");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
        Err(e) => {
            eprintln!("data: uloha cteni spadla: {e}");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

async fn index(State(data): State<Arc<Data>>) -> Response {
    match tokio::task::spawn_blocking(move || data.index_json()).await {
        Ok(Ok(bytes)) => (
            [
                (header::CACHE_CONTROL, "no-cache"),
                (header::CONTENT_TYPE, "application/json"),
            ],
            bytes,
        )
            .into_response(),
        Ok(Err(e)) => {
            eprintln!("data: seznam jmen selhal: {e:#}");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
        Err(e) => {
            eprintln!("data: uloha seznamu jmen spadla: {e}");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

async fn locale(State(data): State<Arc<Data>>) -> Response {
    (
        [
            (header::CACHE_CONTROL, "no-cache"),
            (header::CONTENT_TYPE, "application/json"),
        ],
        data.locale_json(),
    )
        .into_response()
}
