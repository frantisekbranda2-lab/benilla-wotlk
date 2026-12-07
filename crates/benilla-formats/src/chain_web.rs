//! web_client: retezec archivu v prohlizeci (`wasm32`), dvojce `chain.rs`. Prohlizec nema soubory,
//! takze [`Chain`] je jen adresa serveru s daty (`crate::web`, stejny puvod jako stranka) a kazde
//! cteni je dotaz pres HTTP: `GET /data/<jmeno>`, `HEAD` na existenci, `GET /data/__index` seznam
//! jmen a `GET /data/__locale` jazyk instalace. Poradi archivu a jazykovou slozku resi server
//! (nativni `Chain` nad slozkou `Data`); posila surove bajty a jazykovy sloupec DBC se prepisuje
//! tady, stejne jako pri cteni z archivu. Verejne rozhrani je stejne jako u nativni verze, chybi
//! jen `archive_for` (archivy tu nejsou).
//!
//! Vzor: wenilla (`crates/benilla-formats/src/chain.rs`, vetev pro wasm32).

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Mutex, OnceLock, PoisonError};

use anyhow::{anyhow, Context, Result};

use crate::locale::{self, ClientLocale};

/// One entry from a chain listing: an internal path and its uncompressed size.
pub struct ChainEntry {
    pub name: String,
    pub size: u64,
}

/// Retezec v prohlizeci: adresa `/data` na serveru stranky a jazyk, ve kterem server data vydava.
pub struct Chain {
    base: String,
    locale: ClientLocale,
}

/// Seznam jmen ze serveru (`/data/__index`), nacteny jednou za beh; `None`, kdyz ho server nema.
/// Jmena jsou malymi pismeny s `\`, jak je porovnava hash MPQ.
struct NameIndex {
    names: HashSet<String>,
    /// Server rucí za to, ze seznam je uplny: jmeno mimo nej neexistuje a dotaz se neposila.
    complete: bool,
}

static INDEX: OnceLock<Option<NameIndex>> = OnceLock::new();
/// Odpovedi `HEAD` a `404` na jmena mimo seznam, at se rozhrani nepta na stejny soubor stokrat.
static KNOWN: OnceLock<Mutex<HashMap<String, bool>>> = OnceLock::new();
static LOCALE: OnceLock<ClientLocale> = OnceLock::new();

fn key(name: &str) -> String {
    name.replace('/', "\\").to_ascii_lowercase()
}

fn known() -> std::sync::MutexGuard<'static, HashMap<String, bool>> {
    KNOWN
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

/// Jazyk instalace na serveru; bez odpovedi enUS, jako u osamoceneho archivu.
fn host_locale() -> &'static ClientLocale {
    LOCALE.get_or_init(|| {
        let fetched = crate::web::fetch_sync(&format!("{}/__locale", crate::web::data_base()))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
            .and_then(|v| {
                let existing: Vec<String> = v
                    .get("existing")?
                    .as_array()?
                    .iter()
                    .filter_map(|e| e.as_str().map(str::to_string))
                    .collect();
                Some(ClientLocale::from_host(
                    v.get("folder")?.as_str()?,
                    v.get("index")?.as_u64()? as usize,
                    v.get("code")?.as_u64()? as u32,
                    &existing,
                ))
            });
        fetched.unwrap_or_else(ClientLocale::lone_archive)
    })
}

/// The locale folder of the host's `Data` directory (the native twin lists the folder).
pub fn data_locale(_path: &Path) -> Result<String> {
    Ok(host_locale().folder.clone())
}

impl Chain {
    /// Otevre retezec proti serveru stranky. `path` je jen kvuli stejnemu podpisu jako nativne
    /// (`wow_data()` tu vraci `/data`). Nic se pri tom nestahuje krome jazyka (jednou za beh).
    pub fn open(_path: &Path) -> Result<Self> {
        Ok(Self {
            base: crate::web::data_base(),
            locale: host_locale().clone(),
        })
    }

    /// Jazyk urcuje server, pozadavek klienta se tu neuplatni.
    pub fn open_locale(path: &Path, _wanted: &str) -> Result<Self> {
        Self::open(path)
    }

    /// The locale these archives run as.
    pub fn locale(&self) -> &ClientLocale {
        &self.locale
    }

    /// V prohlizeci zadne archivy nejsou.
    pub fn archive_paths(&self) -> impl Iterator<Item = &Path> {
        std::iter::empty()
    }

    fn url_for(&self, name: &str) -> String {
        format!("{}/{}", self.base, crate::web::encode_name(name))
    }

    fn index(&self) -> Option<&'static NameIndex> {
        INDEX
            .get_or_init(|| {
                let bytes = crate::web::fetch_sync(&format!("{}/__index", self.base)).ok()?;
                let v: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
                let names = v
                    .get("names")?
                    .as_array()?
                    .iter()
                    .filter_map(|n| n.as_str().map(key))
                    .collect();
                Some(NameIndex {
                    names,
                    complete: v.get("complete").and_then(|c| c.as_bool()).unwrap_or(false),
                })
            })
            .as_ref()
    }

    /// `Some` kdyz to jde rict bez dotazu na server: jmeno je v seznamu, nebo seznam je uplny,
    /// nebo uz se na nej nekdo ptal.
    fn known_presence(&self, key: &str) -> Option<bool> {
        if let Some(index) = self.index() {
            if index.names.contains(key) {
                return Some(true);
            }
            if index.complete {
                return Some(false);
            }
        }
        known().get(key).copied()
    }

    /// Whether `name` (`/` or `\`, any case) is a readable file.
    pub fn contains(&self, name: &str) -> bool {
        let key = key(name);
        if let Some(found) = self.known_presence(&key) {
            return found;
        }
        let found = crate::web::exists_sync(&self.url_for(name));
        known().insert(key, found);
        found
    }

    /// V prohlizeci neni co vracet: vsechno je za jednou adresou.
    pub fn find_file_archive(&self, _name: &str) -> Option<&Path> {
        None
    }

    /// Read a file by internal path (`/` or `\`): blokujici `GET` (viz `crate::web::fetch_sync`).
    /// Text chyby u chybejiciho souboru je stejny jako nativne, nekteri volajici ho porovnavaji.
    pub fn read(&self, name: &str) -> Result<Vec<u8>> {
        crate::web::trace(name);
        let key = key(name);
        if self.known_presence(&key) == Some(false) {
            return Err(anyhow!("file not in patch chain: {name}"));
        }
        match crate::web::fetch_sync(&self.url_for(name)) {
            Ok(mut bytes) => {
                locale::localize_dbc(name, &mut bytes, self.locale.index);
                Ok(bytes)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                known().insert(key, false);
                Err(anyhow!("file not in patch chain: {name}"))
            }
            Err(e) => Err(anyhow!("fetching {name} from web host: {e}")),
        }
    }

    /// [`Chain::read`], ktere nezdrzi snimek (`crate::web::fetch_async`): pro ctecku souboru
    /// `AssetServer`, ktera cekat umi. Vysledek i texty chyb jsou stejne.
    pub async fn read_async(&self, name: &str) -> Result<Vec<u8>> {
        crate::web::trace(name);
        let key = key(name);
        if self.known_presence(&key) == Some(false) {
            return Err(anyhow!("file not in patch chain: {name}"));
        }
        match crate::web::fetch_async(&self.url_for(name)).await {
            Ok(mut bytes) => {
                locale::localize_dbc(name, &mut bytes, self.locale.index);
                Ok(bytes)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                known().insert(key, false);
                Err(anyhow!("file not in patch chain: {name}"))
            }
            Err(e) => Err(anyhow!("fetching {name} from web host: {e}")),
        }
    }

    /// Adresa, ze ktere by [`Chain::read`] cetl `name`, nebo `None`, kdyz soubor podle seznamu
    /// neni. Pro volajiciho, ktery nesmi zdrzet snimek a stahne si soubor sam asynchronne
    /// (`sound::web_load`). Pozor: takto stazene DBC nema prepsany jazykovy sloupec.
    pub fn url_for_name(&self, name: &str) -> Option<String> {
        crate::web::trace(name);
        (self.known_presence(&key(name)) != Some(false)).then(|| self.url_for(name))
    }

    /// `&mut` alias of [`Chain::read`] for call sites that thread a `&mut Chain`.
    pub fn read_file(&mut self, name: &str) -> Result<Vec<u8>> {
        self.read(name)
    }

    /// Jmena ze seznamu serveru; velikosti v nem nejsou, vraci se 0 (pouzivaji je jen vyvojove
    /// nastroje, ktere v prohlizeci nebezi).
    pub fn list(&self) -> Result<Vec<ChainEntry>> {
        let bytes = crate::web::fetch_sync(&format!("{}/__index", self.base))
            .map_err(|e| anyhow!("fetching chain index: {e}"))?;
        let v: serde_json::Value =
            serde_json::from_slice(&bytes).context("parsing chain index JSON")?;
        let names = v
            .get("names")
            .and_then(|n| n.as_array())
            .context("chain index has no names")?;
        Ok(names
            .iter()
            .filter_map(|n| n.as_str())
            .map(|name| ChainEntry {
                name: name.to_string(),
                size: 0,
            })
            .collect())
    }
}
