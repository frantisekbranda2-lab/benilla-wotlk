//! Web-target chain plumbing (from wenilla): `wasm32-unknown-unknown` has no filesystem, so
//! [`crate::Chain`] answers every read/existence/listing question with an HTTP call against the
//! Data URL scheme the page's own server (`benilla-web-host`) serves — `GET {origin}/data/{encoded
//! name}`, `HEAD` for existence, `GET /data/__index` for the name list. This module is that HTTP
//! shim, plus the same for Hero Defense's loose files under `/hd/` ([`read_loose`]).
//!
//! [`encode_name`] is plain string math with no browser dependency, so it is exercised natively
//! (`tests/web_names.rs`); [`data_base`], [`fetch_sync`], and [`exists_sync`] need `web-sys` and
//! only make sense — and only compile their bodies — on `wasm32`.
//!
//! web_client: [`fetch_sync`] a [`exists_sync`] se nejdriv ptaji zasoby stranky (`web/zasoba.js`),
//! ktera drzi soubory hry v prohlizeci; server dostane jen dotazy na to, co zasoba nezna.
//! [`fetch_async`] je totez bez cekani uvnitr snimku, pro cteni pres `AssetServer`.

/// Percent-encode `name` exactly like JavaScript's `encodeURIComponent`: the unreserved set is
/// `A-Za-z0-9-_.!~*'()`; every other byte, including `\` (chain names are internally
/// backslash-separated), becomes `%XX` uppercase-hex. This is the client half of the Data URL
/// scheme's "the full name percent-encoded as one component" rule — the web host's decode must be
/// this function's exact inverse, so it is kept pure and unit-tested rather than left to whatever
/// a URL-building crate happens to escape.
pub fn encode_name(name: &str) -> String {
    const UNRESERVED: &[u8] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_.!~*'()";
    let mut out = String::with_capacity(name.len());
    for &byte in name.as_bytes() {
        if UNRESERVED.contains(&byte) {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// web_client: volny soubor (mimo archivy hry): nativne z disku, v prohlizeci ze serveru stranky
/// pod stejnou cestou (`/hd/...`, `benilla-web-host`). Chybejici soubor je na obou cilech
/// `ErrorKind::NotFound`.
pub fn read_loose(path: &std::path::Path) -> std::io::Result<Vec<u8>> {
    #[cfg(target_arch = "wasm32")]
    {
        wasm::fetch_sync(&loose_url("", path))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::fs::read(path)
    }
}

/// [`read_loose`] jako text.
pub fn read_loose_to_string(path: &std::path::Path) -> std::io::Result<String> {
    let bytes = read_loose(path)?;
    String::from_utf8(bytes).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
}

/// Jmena ve slozce volnych souboru: `(slozky, soubory)`, serazene. V prohlizeci se pta serveru
/// (`/hd/__list/...`); slozka, ktera neexistuje, je chyba.
pub fn list_loose(dir: &std::path::Path) -> std::io::Result<(Vec<String>, Vec<String>)> {
    #[cfg(target_arch = "wasm32")]
    {
        let rel = std::path::Path::new(
            dir.to_str()
                .and_then(|d| d.strip_prefix("/hd/"))
                .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "mimo /hd"))?,
        );
        let bytes = wasm::fetch_sync(&loose_url("/hd/__list/", rel))?;
        let v: serde_json::Value = serde_json::from_slice(&bytes)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        let names = |key: &str| -> Vec<String> {
            v.get(key)
                .and_then(|a| a.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|n| n.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default()
        };
        Ok((names("dirs"), names("files")))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let (mut dirs, mut files) = (Vec::new(), Vec::new());
        for entry in std::fs::read_dir(dir)?.flatten() {
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if entry.path().is_dir() {
                dirs.push(name);
            } else {
                files.push(name);
            }
        }
        dirs.sort();
        files.sort();
        Ok((dirs, files))
    }
}

/// web_client: soubor `name` ve slozce `dir` volnych souboru bez ohledu na velikost pismen, se
/// jmenem, jak ho ma server. Vypis slozky se nacte jednou a pamatuje se (i to, ze slozka neni),
/// takze dotaz na existenci nestoji po prvnim zadne spojeni.
#[cfg(target_arch = "wasm32")]
pub fn loose_file_in(dir: &std::path::Path, name: &str) -> Option<std::path::PathBuf> {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock, PoisonError};
    static LISTS: OnceLock<Mutex<HashMap<String, Option<Vec<String>>>>> = OnceLock::new();
    let key = dir
        .to_string_lossy()
        .replace('\\', "/")
        .to_ascii_lowercase();
    let mut lists = LISTS
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let files = lists
        .entry(key)
        .or_insert_with(|| list_loose(dir).ok().map(|(_, files)| files));
    let found = files
        .as_ref()?
        .iter()
        .find(|f| f.eq_ignore_ascii_case(name))?;
    Some(dir.join(found))
}

/// Adresa volneho souboru na serveru stranky: `prefix` a cesta, kazda jeji cast zakodovana zvlast.
#[cfg(target_arch = "wasm32")]
fn loose_url(prefix: &str, path: &std::path::Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    let parts: Vec<String> = text
        .split('/')
        .filter(|p| !p.is_empty())
        .map(encode_name)
        .collect();
    let origin = web_sys::window()
        .and_then(|w| w.location().origin().ok())
        .unwrap_or_default();
    if prefix.is_empty() {
        format!("{origin}/{}", parts.join("/"))
    } else {
        format!("{origin}{prefix}{}", parts.join("/"))
    }
}

#[cfg(target_arch = "wasm32")]
mod wasm {
    use wasm_bindgen::JsValue;
    use web_sys::XmlHttpRequest;

    /// The root every chain fetch is served from: `/data` under this page's own origin. The web
    /// host answers both the client bundle and the `/data/*` routes from one process, so
    /// there is never a cross-origin question to configure — this is the whole answer.
    pub fn data_base() -> String {
        let origin = web_sys::window()
            .expect("benilla_formats::web only runs inside a browser tab")
            .location()
            .origin()
            .expect("window.location.origin");
        format!("{origin}/data")
    }

    /// Append `name` to the page's boot-read trace, if the page armed one: a page that defines
    /// `window.__benilla_boottrace = []` before `init()` gets every chain read's raw backslash
    /// name pushed in true first-need order, the list of files a boot needs (for preloading
    /// them later). Without the array this is one snapshotted `Reflect::get` for the whole
    /// session and per-call nothing — tracing must cost the boot it measures as close to zero
    /// as possible.
    pub fn trace(name: &str) {
        use wasm_bindgen::JsCast;
        thread_local! {
            static TRACE: std::cell::OnceCell<Option<js_sys::Array>> =
                const { std::cell::OnceCell::new() };
        }
        TRACE.with(|cell| {
            let arr = cell.get_or_init(|| {
                let window = web_sys::window()?;
                js_sys::Reflect::get(&window, &"__benilla_boottrace".into())
                    .ok()?
                    .dyn_into::<js_sys::Array>()
                    .ok()
            });
            if let Some(arr) = arr {
                arr.push(&name.into());
            }
        });
    }

    /// web_client: zepta se stranky na soubor `url` v jeji zasobe (`web/zasoba.js`): zavola
    /// `window.<hook>(url)`. Zasoba drzi soubory hry v prohlizeci, aby je klient nemusel po jednom
    /// tahat ze serveru. Stranka bez zasoby hacky nema a odpoved je vzdy `undefined`: "nevim,
    /// zeptej se serveru".
    fn ask_page(hook: &str, url: &str) -> JsValue {
        use wasm_bindgen::JsCast;
        let Some(window) = web_sys::window() else {
            return JsValue::UNDEFINED;
        };
        let Ok(found) = js_sys::Reflect::get(&window, &hook.into()) else {
            return JsValue::UNDEFINED;
        };
        match found.dyn_ref::<js_sys::Function>() {
            Some(function) => function
                .call1(&JsValue::NULL, &url.into())
                .unwrap_or(JsValue::UNDEFINED),
            None => JsValue::UNDEFINED,
        }
    }

    /// A blocking `XMLHttpRequest` GET: the status and, for a 200, the raw response bytes.
    ///
    /// A sync XHR's `responseType` is stuck at the default `""` (text), so an `arraybuffer`
    /// response type — the normal way to get binary out of an XHR — isn't available here. The
    /// standard workaround, used below, is `override_mime_type("text/plain; charset=x-user-defined")`:
    /// it forces the browser to decode the response body as one code unit (0x00-0xFF) per byte
    /// instead of guessing UTF-8 and mangling anything non-ASCII into U+FFFD, so `response_text()`
    /// round-trips arbitrary binary losslessly through `& 0xFF`.
    fn get(url: &str) -> std::io::Result<(u16, Vec<u8>)> {
        let xhr = XmlHttpRequest::new().map_err(js_err)?;
        xhr.open_with_async("GET", url, false).map_err(js_err)?;
        xhr.override_mime_type("text/plain; charset=x-user-defined")
            .map_err(js_err)?;
        xhr.send().map_err(js_err)?;
        let status = xhr.status().map_err(js_err)?;
        if status != 200 {
            return Ok((status, Vec::new()));
        }
        let text = xhr.response_text().map_err(js_err)?.unwrap_or_default();
        Ok((
            status,
            text.chars().map(|c| (c as u32 & 0xff) as u8).collect(),
        ))
    }

    /// A blocking GET of `url`, returning the raw response bytes.
    ///
    /// Synchronous on purpose: [`crate::Chain::read`] is called from Bevy systems on the main
    /// thread today — `WorldAssets` and ~60 other call sites read the chain synchronously — and
    /// making the whole call chain async to reach it would ripple through every one of them. A
    /// *synchronous* `XMLHttpRequest` is the one browser primitive that can return bytes from a
    /// call that must return before the function does; the Bevy `AssetReader` path
    /// (`benilla-assets`) is already `async` end to end, so it uses `fetch` instead (no such
    /// constraint there).
    ///
    /// web_client: nejdriv zasoba stranky. Co v ni je, cte se z disku prohlizece pres adresu
    /// blobu (stejnym synchronnim dotazem, jen bez site); o cem zasoba vi, ze na serveru neni,
    /// je `NotFound` bez dotazu. Server se pta jen na to, co zasoba nezna.
    pub fn fetch_sync(url: &str) -> std::io::Result<Vec<u8>> {
        let not_found = || std::io::Error::new(std::io::ErrorKind::NotFound, url.to_string());
        let stocked = ask_page("__benilla_zasoba", url);
        if stocked.is_null() {
            return Err(not_found());
        }
        if let Some(blob) = stocked.as_string() {
            // Prazdny soubor nema co cist.
            if blob.is_empty() {
                return Ok(Vec::new());
            }
            if let Ok((200, bytes)) = get(&blob) {
                return Ok(bytes);
            }
            // Ulozena kopie nejde precist (uloziste prohlizece je poskozene nebo ho prohlizec
            // uklidil): stranka ji zahodi a soubor se vezme ze serveru.
            ask_page("__benilla_zasoba_vadny", url);
        }
        match get(url)? {
            (200, bytes) => Ok(bytes),
            (404, _) => Err(not_found()),
            (status, _) => Err(std::io::Error::other(format!("{url}: HTTP {status}"))),
        }
    }

    /// web_client: [`fetch_sync`], ktere nezdrzi snimek, pro volajiciho, ktery cekat umi (ctecka
    /// souboru pro `AssetServer`, `benilla-assets`). Stranka (`web/zasoba.js`,
    /// `window.__benilla_zasoba_cti`) vrati slib: bajty souboru ze zasoby, nebo ze serveru, kdyz
    /// ho zasoba nezna, a `null`, kdyz soubor neni. Cteni z disku prohlizece i ze site pak bezi
    /// vedle a klient mezitim kresli dal. Stranka bez tohoto haku: blokujici cesta jako driv.
    pub async fn fetch_async(url: &str) -> std::io::Result<Vec<u8>> {
        use wasm_bindgen::JsCast;
        let Ok(reading) = ask_page("__benilla_zasoba_cti", url).dyn_into::<js_sys::Promise>()
        else {
            return fetch_sync(url);
        };
        let read = js_sys::futures::JsFuture::from(reading)
            .await
            .map_err(js_err)?;
        if read.is_null() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                url.to_string(),
            ));
        }
        let buffer = read
            .dyn_into::<js_sys::ArrayBuffer>()
            .map_err(|_| std::io::Error::other(format!("{url}: stranka nevratila bajty")))?;
        Ok(js_sys::Uint8Array::new(&buffer).to_vec())
    }

    /// A blocking `HEAD` request: does the web host have this name? No body to decode, so no mime
    /// override is needed — just the status line.
    ///
    /// web_client: co vi zasoba stranky, na to se server nepta.
    pub fn exists_sync(url: &str) -> bool {
        if let Some(known) = ask_page("__benilla_zasoba_ma", url).as_bool() {
            return known;
        }
        let Ok(xhr) = XmlHttpRequest::new() else {
            return false;
        };
        if xhr.open_with_async("HEAD", url, false).is_err() {
            return false;
        }
        if xhr.send().is_err() {
            return false;
        }
        xhr.status().map(|status| status == 200).unwrap_or(false)
    }

    fn js_err(e: JsValue) -> std::io::Error {
        std::io::Error::other(format!("{e:?}"))
    }
}

#[cfg(target_arch = "wasm32")]
pub use wasm::{data_base, exists_sync, fetch_async, fetch_sync, trace};
