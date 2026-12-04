//! `/hd`: volne soubory Hero Defense z disku, ktere klient na Windows cte primo ze slozek:
//! modely a obrazky (`/hd/assets`, slozka `assets` modulu), menu (`/hd/glue`) a addony
//! (`/hd/Interface/AddOns`). Jmena se hledaji bez ohledu na velikost pismen, jako na Windows.
//!
//! - `GET`/`HEAD /hd/<koren>/<cesta>`: soubor.
//! - `GET /hd/__list/<koren>/<cesta>`: obsah slozky jako `{"dirs":[...],"files":[...]}`.
//!
//! Bez dlouhe cache: jsou to nase soubory a pri vyvoji se meni.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::extract::State;
use axum::http::{header, Method, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;

/// Koreny: cast adresy za `/hd/` a slozka na disku.
pub type Roots = Arc<Vec<(&'static str, PathBuf)>>;

pub fn router(roots: Roots) -> Router {
    Router::new()
        .route("/hd/__list/{*path}", get(list))
        .route("/hd/{*path}", get(file).head(file))
        .with_state(roots)
}

/// Cast adresy za `prefix`, dekodovana, s `/` jako oddelovacem.
fn tail(uri: &Uri, prefix: &str) -> String {
    let raw = uri.path().strip_prefix(prefix).unwrap_or("");
    percent_encoding::percent_decode_str(raw)
        .decode_utf8_lossy()
        .replace('\\', "/")
}

/// Najde `rel` pod nekterym korenem. Kazda cast cesty se hleda ve vypisu slozky bez ohledu na
/// velikost pismen; `..`, prazdne casti a cokoli s dvojteckou se odmitne, takze cesta koren
/// neopusti.
pub fn resolve(roots: &[(&'static str, PathBuf)], rel: &str) -> Option<PathBuf> {
    let rel = rel.trim_matches('/');
    let (root, rest) = roots.iter().find_map(|(prefix, dir)| {
        let head = rel.get(..prefix.len())?;
        if !head.eq_ignore_ascii_case(prefix) {
            return None;
        }
        match &rel[prefix.len()..] {
            "" => Some((dir, "")),
            rest => rest.strip_prefix('/').map(|rest| (dir, rest)),
        }
    })?;
    let mut path = root.clone();
    for part in rest.split('/').filter(|p| !p.is_empty()) {
        if part == "." || part == ".." || part.contains(':') {
            return None;
        }
        path = find_child(&path, part)?;
    }
    Some(path)
}

fn find_child(dir: &Path, name: &str) -> Option<PathBuf> {
    let exact = dir.join(name);
    if exact.exists() {
        return Some(exact);
    }
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(name))
        .map(|e| e.path())
}

async fn file(method: Method, uri: Uri, State(roots): State<Roots>) -> Response {
    let rel = tail(&uri, "/hd/");
    let head = method == Method::HEAD;
    let read = tokio::task::spawn_blocking(move || {
        let path = resolve(&roots, &rel).filter(|p| p.is_file())?;
        if head {
            return Some(Vec::new());
        }
        std::fs::read(path).ok()
    })
    .await;
    match read {
        Ok(Some(bytes)) => (
            [
                (header::CONTENT_TYPE, "application/octet-stream"),
                (header::CACHE_CONTROL, "no-cache"),
            ],
            bytes,
        )
            .into_response(),
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// Obsah slozky `rel` jako telo `/hd/__list/...`: `{"dirs":[...],"files":[...]}`, serazene.
/// `None`, kdyz to slozka neni. Blokuje.
pub fn list_json(roots: &[(&'static str, PathBuf)], rel: &str) -> Option<String> {
    let dir = resolve(roots, rel).filter(|p| p.is_dir())?;
    let (mut dirs, mut files) = (Vec::new(), Vec::new());
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if entry.path().is_dir() {
            dirs.push(name);
        } else {
            files.push(name);
        }
    }
    dirs.sort();
    files.sort();
    Some(serde_json::json!({ "dirs": dirs, "files": files }).to_string())
}

async fn list(uri: Uri, State(roots): State<Roots>) -> Response {
    let rel = tail(&uri, "/hd/__list/");
    let listed = tokio::task::spawn_blocking(move || list_json(&roots, &rel)).await;
    match listed {
        Ok(Some(body)) => (
            [
                (header::CONTENT_TYPE, "application/json"),
                (header::CACHE_CONTROL, "no-cache"),
            ],
            body,
        )
            .into_response(),
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}
