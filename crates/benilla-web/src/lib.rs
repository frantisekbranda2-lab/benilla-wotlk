//! Vstupni bod klienta pro prohlizec, treti spoustec vedle `benilla` a `benilla-worldview`: nese
//! jen razitko sestaveni a preda rizeni `benilla_app::run`. `web/index.html` nacte lepidlo, ktere
//! z teto knihovny vyrobi `wasm-bindgen --target web` (`web/build.sh`); `start` se spusti sam, jakmile
//! se modul vytvori. Vzor: wenilla (`crates/wenilla/src/lib.rs`).

// Mimo wasm32 je knihovna prazdna, at `cargo build --workspace` na Windows nic nelinkuje navic.
#![cfg(target_arch = "wasm32")]

use wasm_bindgen::prelude::*;

use benilla_app::BuildId;

/// Nastavi hlaseni padu do konzole a spusti aplikaci. Navratova hodnota `run` se zahazuje: v
/// prohlizeci winit preda smycku prohlizeci (`requestAnimationFrame`) a vrati se hned, stranka
/// zadny navratovy kod nema.
#[wasm_bindgen(start)]
pub fn start() {
    console_error_panic_hook::set_once();
    benilla_app::run(BuildId {
        version: env!("CARGO_PKG_VERSION"),
        describe: env!("BENILLA_GIT_DESCRIBE"),
        sha: env!("BENILLA_GIT_SHA"),
        short: env!("BENILLA_GIT_SHORT"),
        date: env!("BENILLA_GIT_DATE"),
        profile: env!("BENILLA_PROFILE"),
        project_dir: env!("BENILLA_PROJECT_DIR"),
        ..Default::default()
    });
}
