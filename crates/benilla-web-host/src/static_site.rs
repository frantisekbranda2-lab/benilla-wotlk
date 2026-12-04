//! Stranka klienta: vsechno, co `web/build.sh` zapise do `web/dist` (`index.html`,
//! `benilla_web.js`, `benilla_web_bg.wasm`). Bez dlouhe cache: wasm se meni s kazdym sestavenim a
//! jmeno souboru zustava. Podle wenilly (`wenilla-host/src/static_site.rs`).
//!
//! Zabalene kopie (`.br`, `.gz`), ktere `web/build.sh` uklada vedle souboru, server vyda misto
//! puvodniho, kdyz je prohlizec umi: klient ma pres 180 MB, zabaleny brotli kolem 18 MB.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::{HeaderName, HeaderValue};
use axum::middleware::Next;
use axum::response::Response;
use tower_http::services::ServeDir;
use tower_http::set_header::SetResponseHeaderLayer;

/// Hlavicka s velikosti souboru `.wasm` pred zabalenim. U zabaleneho prenosu ji `Content-Length`
/// nerika a stranka z ni pocita, kolik procent klienta uz ma.
const SIZE_HEADER: &str = "x-hd-velikost";

async fn unpacked_size(State(www): State<Arc<PathBuf>>, req: Request, next: Next) -> Response {
    let name = req.uri().path().trim_start_matches('/').to_owned();
    let mut response = next.run(req).await;
    // Jen soubor primo ve slozce stranky: jmeno bez cesty nikam jinam nevede.
    let plain = !name.contains(['/', '\\', ':']);
    if plain && name.ends_with(".wasm") && response.status().is_success() {
        if let Ok(meta) = tokio::fs::metadata(www.join(&name)).await {
            response.headers_mut().insert(
                HeaderName::from_static(SIZE_HEADER),
                HeaderValue::from(meta.len()),
            );
        }
    }
    response
}

pub fn router(www: &Path) -> axum::Router {
    let serve = ServeDir::new(www)
        .append_index_html_on_directories(true)
        .precompressed_br()
        .precompressed_gzip();
    axum::Router::new()
        .fallback_service(
            tower::ServiceBuilder::new()
                .layer(SetResponseHeaderLayer::overriding(
                    axum::http::header::CACHE_CONTROL,
                    HeaderValue::from_static("no-cache"),
                ))
                // Izolace puvodu: predpoklad pro `SharedArrayBuffer`, kdyby klient nekdy bezel ve
                // vice vlaknech. Stranka nema zadne cizi zdroje, takze nic nestoji.
                .layer(SetResponseHeaderLayer::overriding(
                    HeaderName::from_static("cross-origin-opener-policy"),
                    HeaderValue::from_static("same-origin"),
                ))
                .layer(SetResponseHeaderLayer::overriding(
                    HeaderName::from_static("cross-origin-embedder-policy"),
                    HeaderValue::from_static("require-corp"),
                ))
                .service(serve),
        )
        .layer(axum::middleware::from_fn_with_state(
            Arc::new(www.to_path_buf()),
            unpacked_size,
        ))
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::{header, Request, StatusCode};
    use tower::ServiceExt;

    use super::*;

    fn site(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "benilla-web-host-test-site-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("index.html"), "<p>stranka</p>").unwrap();
        std::fs::write(dir.join("hra.wasm"), vec![7u8; 5000]).unwrap();
        dir
    }

    async fn get(dir: &Path, path: &str, accept: Option<&str>) -> Response {
        let mut request = Request::get(path);
        if let Some(accept) = accept {
            request = request.header(header::ACCEPT_ENCODING, accept);
        }
        router(dir)
            .oneshot(request.body(Body::empty()).unwrap())
            .await
            .unwrap()
    }

    async fn body(response: Response) -> Vec<u8> {
        axum::body::to_bytes(response.into_body(), 1 << 20)
            .await
            .unwrap()
            .to_vec()
    }

    #[tokio::test]
    async fn a_packed_copy_is_served_to_a_browser_that_takes_it() {
        let dir = site("packed");
        std::fs::write(dir.join("hra.wasm.br"), b"zabaleno brotli").unwrap();
        std::fs::write(dir.join("hra.wasm.gz"), b"zabaleno gzip").unwrap();

        let packed = get(&dir, "/hra.wasm", Some("gzip, deflate, br")).await;
        assert_eq!(packed.status(), StatusCode::OK);
        assert_eq!(packed.headers()[header::CONTENT_ENCODING], "br");
        // Velikost pred zabalenim jde zvlast, at ma stranka z ceho pocitat procenta.
        assert_eq!(packed.headers()[SIZE_HEADER], "5000");
        assert_eq!(body(packed).await, b"zabaleno brotli");

        let gzip = get(&dir, "/hra.wasm", Some("gzip")).await;
        assert_eq!(gzip.headers()[header::CONTENT_ENCODING], "gzip");
        assert_eq!(gzip.headers()[SIZE_HEADER], "5000");
        assert_eq!(body(gzip).await, b"zabaleno gzip");

        let plain = get(&dir, "/hra.wasm", None).await;
        assert!(plain.headers().get(header::CONTENT_ENCODING).is_none());
        assert_eq!(plain.headers()[SIZE_HEADER], "5000");
        assert_eq!(body(plain).await.len(), 5000);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn without_a_packed_copy_the_file_goes_as_it_is() {
        let dir = site("plain");
        let response = get(&dir, "/hra.wasm", Some("gzip, deflate, br")).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert!(response.headers().get(header::CONTENT_ENCODING).is_none());
        assert_eq!(response.headers()[SIZE_HEADER], "5000");
        assert_eq!(response.headers()[header::CACHE_CONTROL], "no-cache");
        assert_eq!(body(response).await.len(), 5000);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn the_size_header_is_only_for_the_client_file() {
        let dir = site("other");
        let page = get(&dir, "/", None).await;
        assert_eq!(page.status(), StatusCode::OK);
        assert!(page.headers().get(SIZE_HEADER).is_none());
        let missing = get(&dir, "/neni.wasm", None).await;
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
        assert!(missing.headers().get(SIZE_HEADER).is_none());
        // Jmeno s cestou se do slozky stranky nepocita.
        let outside = get(&dir, "/x/..%2Fhra.wasm", None).await;
        assert!(outside.headers().get(SIZE_HEADER).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
