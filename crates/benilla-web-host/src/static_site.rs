//! Stranka klienta: vsechno, co `web/build.sh` zapise do `web/dist` (`index.html`,
//! `benilla_web.js`, `benilla_web_bg.wasm`). Bez dlouhe cache: wasm se meni s kazdym sestavenim a
//! jmeno souboru zustava. Podle wenilly (`wenilla-host/src/static_site.rs`).

use std::path::Path;

use axum::http::{HeaderName, HeaderValue};
use tower_http::services::ServeDir;
use tower_http::set_header::SetResponseHeaderLayer;

pub fn router(www: &Path) -> axum::Router {
    let serve = ServeDir::new(www)
        .append_index_html_on_directories(true)
        .precompressed_br()
        .precompressed_gzip();
    axum::Router::new().fallback_service(
        tower::ServiceBuilder::new()
            .layer(SetResponseHeaderLayer::overriding(
                axum::http::header::CACHE_CONTROL,
                HeaderValue::from_static("no-cache"),
            ))
            // Izolace puvodu: predpoklad pro `SharedArrayBuffer`, kdyby klient nekdy bezel ve vice
            // vlaknech. Stranka nema zadne cizi zdroje, takze nic nestoji.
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
}
