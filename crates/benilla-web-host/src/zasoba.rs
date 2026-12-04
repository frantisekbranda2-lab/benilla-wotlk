//! Zasoba: soubory hry, ktere si stranka stahne jednim proudem a necha si je v prohlizeci.
//!
//! Klient v prohlizeci cte kazdy soubor zvlast (`GET /data/<jmeno>`, `GET /hd/<cesta>`), a nez
//! stoji ve svete, jsou to tisice dotazu. Na jednom pocitaci to nevadi. Pres internet ale kazdy
//! dotaz ceka na cestu tam a zpet, nacteni trva minuty a prohlizec, ktery stranku otevrel pres
//! varovani o certifikatu, si navic nic neulozi a priste stahuje vsechno znovu. Zasoba z tisicu
//! dotazu dela jeden a ulozeni bere na sebe stranka (`web/zasoba.js`, IndexedDB):
//!
//! - `GET /data/__zasoba`: co klient potrebuje, jako
//!   `{"pred":N,"polozky":[[klic,velikost,znacka],...],"chybi":[klic,...]}`. Prvnich `N` polozek
//!   stranka stahne pred spustenim klienta, zbytek na pozadi. `znacka` se zmeni, kdyz se zmeni
//!   soubor: podle ni stranka pozna, co uz ma. `chybi` jsou soubory, ktere klient hleda a nejsou;
//!   stranka na ne odpovi sama.
//! - `POST /data/__zasoba` s `{"chci":[klic,...]}`: proud zaznamu v poradi zadosti. Zaznam je
//!   poradi klice v zadosti (`u32`), delka (`u32`, oba little-endian) a tolik bajtu; delka
//!   `0xFFFFFFFF` znamena, ze soubor neni.
//!
//! Klic je cesta z adresy souboru, dekodovana, malymi pismeny a s `/`: `/data/interface/...`,
//! `/hd/assets/...`, `/hd/__list/...` (vypis slozky), `/data/__index` a `/data/__locale`.
//!
//! Co klient potrebuje, vi server ze dvou seznamu: `zasoba.txt` u stranky (dela se pri vyvoji,
//! `docs/WEB_KLIENT.md`) a z toho, na co se klienti ptali zvlast. To si pamatuje a s `--state`
//! i uklada (`hd-web-nauceno.txt`), takze se zasoba po zmene hry doplni sama. V seznamech jsou
//! jen jmena souboru; ktere z nich existuji a jak jsou velke, zjistuje server pokazde znovu.
//!
//! Zasoba nic neotvira: vydava tytez soubory jako `/data` a `/hd`, za stejnou branou.

use std::collections::HashSet;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll};
use std::time::{Instant, UNIX_EPOCH};

use axum::body::{Body, Bytes};
use axum::extract::{DefaultBodyLimit, Request, State};
use axum::http::{header, HeaderName, HeaderValue, Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use tower_http::compression::CompressionLayer;
use tower_http::set_header::SetResponseHeaderLayer;

use crate::data::Data;
use crate::loose::{self, Roots};

/// Seznam u stranky (`web/zasoba.txt`, do slozky stranky ho kopiruje `web/build.sh`).
const SEED_FILE: &str = "zasoba.txt";
/// Co se server naucil, ve slozce `--state`.
const LEARNED_FILE: &str = "hd-web-nauceno.txt";
/// Radek seznamu, ktery deli soubory pred startem od souboru na pozadi.
const DIVIDER: &str = "---";
const INDEX_KEY: &str = "/data/__index";
const LOCALE_KEY: &str = "/data/__locale";

/// Nejdelsi klic. Cesty v archivech hry maji nejvys 260 znaku.
const MAX_KEY: usize = 300;
/// Kolik klicu si server zapamatuje nad seznam u stranky. Strop je tu proti zahlceni: klice
/// prichazeji z adres dotazu.
const MAX_LEARNED: usize = 20_000;
/// Kolik souboru jde chtit jednou zadosti.
const MAX_WANTED: usize = 60_000;
const MAX_BODY: usize = 8 << 20;
/// Delka zaznamu, ktera rika "soubor neni".
const MISSING: u32 = u32::MAX;
/// Male soubory se do proudu skladaji po takovych kusech, vetsi jdou kazdy zvlast.
const BATCH: usize = 256 << 10;
/// Archiv do teto velikosti se pro znacku precte cely, z vetsiho jen okraje.
const HASH_WHOLE: u64 = 64 << 20;
const HASH_EDGE: u64 = 1 << 20;

/// Odkud zasoba bere soubory hry (`/data`). Zkousky maji nahrazku bez archivu.
pub trait GameFiles: Send + Sync + 'static {
    /// Velikost souboru `name` (oddelovac `\`) a znacka archivu, ze ktereho se cte.
    fn stat(&self, name: &str) -> Option<(u64, String)>;
    /// Surove bajty souboru `name`. Blokuje.
    fn read(&self, name: &str) -> Option<Vec<u8>>;
    /// Telo `/data/__index`. Prvni volani muze blokovat.
    fn index_json(&self) -> Option<Bytes>;
    /// Telo `/data/__locale`.
    fn locale_json(&self) -> String;
}

/// Soubory z retezce archivu.
struct ChainFiles {
    data: Arc<Data>,
    /// Znacka kazdeho archivu retezce.
    tags: Vec<(PathBuf, String)>,
}

impl ChainFiles {
    fn new(data: Arc<Data>) -> Self {
        let tags = data
            .chain()
            .archive_paths()
            .map(|path| (path.to_path_buf(), archive_tag(path, HASH_WHOLE)))
            .collect();
        Self { data, tags }
    }
}

impl GameFiles for ChainFiles {
    fn stat(&self, name: &str) -> Option<(u64, String)> {
        // `archive_for` nevrati archiv, ve kterem je soubor jen znackou smazani.
        let archive = self.data.chain().archive_for(name).ok()?;
        let size = archive.file_size(name)?;
        let tag = self
            .tags
            .iter()
            .find_map(|(path, tag)| (path == archive.path()).then_some(tag))?;
        Some((u64::from(size), tag.clone()))
    }

    fn read(&self, name: &str) -> Option<Vec<u8>> {
        self.data.read(name).ok()
    }

    fn index_json(&self) -> Option<Bytes> {
        match self.data.index_json() {
            Ok(body) => Some(body),
            Err(e) => {
                eprintln!("zasoba: seznam jmen selhal: {e:#}");
                None
            }
        }
    }

    fn locale_json(&self) -> String {
        self.data.locale_json()
    }
}

/// Znacka obsahu: zacatek otisku SHA-256.
fn content_tag(bytes: &[u8]) -> String {
    hex(&ring::digest::digest(&ring::digest::SHA256, bytes).as_ref()[..4])
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Znacka archivu. Maly archiv (takove jsou nase vlastni) se otiskne cely. Z velkeho se bere
/// delka, zacatek s hlavickou a konec, kde ma archiv tabulky s polohou a velikosti vsech souboru:
/// zmena kterehokoli souboru je zmeni. Cas souboru se nepouziva, aby kopie slozky `Data` na jiny
/// disk nebo pocitac nedelala ze vsech souboru nove.
fn archive_tag(path: &Path, whole: u64) -> String {
    fn digest(path: &Path, whole: u64) -> std::io::Result<String> {
        let mut file = std::fs::File::open(path)?;
        let len = file.metadata()?.len();
        let mut ctx = ring::digest::Context::new(&ring::digest::SHA256);
        ctx.update(&len.to_le_bytes());
        let mut buf = vec![0u8; 1 << 20];
        let mut feed = |file: &mut std::fs::File, mut left: u64| -> std::io::Result<()> {
            while left > 0 {
                let want = left.min(buf.len() as u64) as usize;
                let got = file.read(&mut buf[..want])?;
                if got == 0 {
                    break;
                }
                ctx.update(&buf[..got]);
                left -= got as u64;
            }
            Ok(())
        };
        if len <= whole {
            feed(&mut file, len)?;
        } else {
            let edge = HASH_EDGE.min(whole);
            feed(&mut file, edge)?;
            file.seek(SeekFrom::Start(len - edge))?;
            feed(&mut file, edge)?;
        }
        Ok(hex(&ctx.finish().as_ref()[..4]))
    }
    digest(path, whole).unwrap_or_else(|e| {
        eprintln!("zasoba: znacka archivu {} selhala: {e}", path.display());
        // Bez znacky by klient soubory z archivu nikdy nepovazoval za zmenene; cas spusteni je
        // zmeni aspon pri kazdem behu serveru.
        format!("x{:x}", UNIX_EPOCH.elapsed().map_or(0, |d| d.as_secs()))
    })
}

/// Je `key` klic souboru: cesta pod `/data/` nebo `/hd/`, malymi pismeny, s `/`, bez `..`?
fn valid_key(key: &str) -> bool {
    (key.starts_with("/data/") || key.starts_with("/hd/"))
        && key.len() <= MAX_KEY
        && key
            .bytes()
            .all(|b| (0x20..0x7f).contains(&b) && !b.is_ascii_uppercase() && b != b'\\')
        && !key.split('/').any(|part| part == "." || part == "..")
}

/// Klic z cesty v adrese dotazu na jeden soubor. `None` pro adresy, ktere soubor nejsou
/// (`/data/__zasoba`) nebo ktere server do seznamu nebere (jine nez ASCII).
fn key_of(path: &str) -> Option<String> {
    let decoded = percent_encoding::percent_decode_str(path)
        .decode_utf8()
        .ok()?;
    let key = decoded.replace('\\', "/").to_ascii_lowercase();
    (valid_key(&key) && !key.starts_with("/data/__")).then_some(key)
}

/// Kde se klic cte.
enum Source<'a> {
    Index,
    Locale,
    /// Soubor z archivu, jmeno s `\`.
    Data(String),
    /// Vypis slozky pod `/hd`.
    List(&'a str),
    /// Soubor pod `/hd`.
    Hd(&'a str),
}

fn source(key: &str) -> Option<Source<'_>> {
    if !valid_key(key) {
        return None;
    }
    match key {
        INDEX_KEY => Some(Source::Index),
        LOCALE_KEY => Some(Source::Locale),
        _ => {
            if let Some(name) = key.strip_prefix("/data/") {
                (!name.is_empty() && !name.starts_with("__"))
                    .then(|| Source::Data(name.replace('/', "\\")))
            } else if let Some(rel) = key.strip_prefix("/hd/__list/") {
                Some(Source::List(rel))
            } else {
                key.strip_prefix("/hd/").map(Source::Hd)
            }
        }
    }
}

/// Seznam u stranky: klic na radku, `#` uvozuje poznamku, radek `---` deli soubory pred startem
/// od souboru na pozadi (bez nej jsou vsechny pred startem). Vraci klice, kolik jich je pred
/// startem a kolik radku klic nebylo.
fn parse_seed(text: &str) -> (Vec<String>, usize, usize) {
    let mut keys = Vec::new();
    let mut seen = HashSet::new();
    let mut before = None;
    let mut bad = 0;
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line == DIVIDER {
            before.get_or_insert(keys.len());
        } else if !valid_key(line) || line.starts_with("/data/__") {
            bad += 1;
        } else if seen.insert(line) {
            keys.push(line.to_owned());
        }
    }
    let before = before.unwrap_or(keys.len());
    (keys, before, bad)
}

/// Klice, ktere se server naucil z dotazu na jednotlive soubory.
struct Learned {
    /// V poradi, v jakem prisly.
    keys: Vec<String>,
    /// Vsechny zname klice, i ty ze seznamu u stranky.
    known: HashSet<String>,
    /// Soubor, kam se nove klice pripisuji.
    file: Option<std::fs::File>,
    /// Uz se ohlasilo, ze je seznam plny nebo ze nejde zapsat.
    warned: bool,
}

/// Co klient potrebuje, s velikostmi a znackami: telo `GET /data/__zasoba`.
#[derive(Debug, Default, PartialEq)]
pub struct Manifest {
    /// Tolik prvnich polozek chce klient pred startem.
    pub before: usize,
    pub entries: Vec<(String, u64, String)>,
    /// Klice, ktere klient hleda a nejsou.
    pub missing: Vec<String>,
}

impl Manifest {
    fn json(&self) -> String {
        let entries: Vec<serde_json::Value> = self
            .entries
            .iter()
            .map(|(key, size, tag)| serde_json::json!([key, size, tag]))
            .collect();
        serde_json::json!({ "pred": self.before, "polozky": entries, "chybi": self.missing })
            .to_string()
    }

    fn megabytes(entries: &[(String, u64, String)]) -> u64 {
        (entries.iter().map(|e| e.1).sum::<u64>() + (1 << 19)) >> 20
    }

    /// Radek do uvodniho vypisu serveru.
    pub fn summary(&self) -> String {
        let (before, background) = self.entries.split_at(self.before);
        format!(
            "{} souboru pred startem ({} MB), {} na pozadi ({} MB), {} klient hleda marne",
            before.len(),
            Self::megabytes(before),
            background.len(),
            Self::megabytes(background),
            self.missing.len()
        )
    }
}

pub struct Zasoba {
    files: Box<dyn GameFiles>,
    roots: Roots,
    /// Klice ze seznamu u stranky; prvnich `seed_before` chce klient pred startem.
    seed: Vec<String>,
    seed_before: usize,
    learned: Mutex<Learned>,
}

impl Zasoba {
    /// Zasoba nad retezcem archivu. `www` je slozka stranky se seznamem, `state` slozka, kam se
    /// uklada, co se server naucil (bez ni si to pamatuje jen do vypnuti).
    pub fn new(data: Arc<Data>, roots: Roots, www: &Path, state: Option<&Path>) -> Self {
        Self::with_files(Box::new(ChainFiles::new(data)), roots, www, state)
    }

    fn with_files(
        files: Box<dyn GameFiles>,
        roots: Roots,
        www: &Path,
        state: Option<&Path>,
    ) -> Self {
        let seed_path = www.join(SEED_FILE);
        let (seed, seed_before) = match std::fs::read_to_string(&seed_path) {
            Ok(text) => {
                let (seed, before, bad) = parse_seed(&text);
                if bad > 0 {
                    eprintln!(
                        "zasoba: {} ma {bad} radku, ktere nejsou klic souboru; preskakuji je",
                        seed_path.display()
                    );
                }
                (seed, before)
            }
            Err(_) => (Vec::new(), 0),
        };
        let mut known: HashSet<String> = seed.iter().cloned().collect();
        let mut keys = Vec::new();
        let mut file = None;
        if let Some(dir) = state {
            let path = dir.join(LEARNED_FILE);
            if let Ok(text) = std::fs::read_to_string(&path) {
                for line in text.lines().map(str::trim) {
                    let fits = keys.len() < MAX_LEARNED;
                    if fits && key_of(line).as_deref() == Some(line) && known.insert(line.into()) {
                        keys.push(line.to_owned());
                    }
                }
            }
            let opened = std::fs::create_dir_all(dir).and_then(|()| {
                std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&path)
            });
            match opened {
                Ok(opened) => file = Some(opened),
                Err(e) => eprintln!("zasoba: {} nejde otevrit k zapisu: {e}", path.display()),
            }
        }
        Self {
            files,
            roots,
            seed,
            seed_before,
            learned: Mutex::new(Learned {
                keys,
                known,
                file,
                warned: false,
            }),
        }
    }

    /// Radek do uvodniho vypisu serveru: kolik toho zasoba drzi a odkud to vi. Seznam jmen a jazyk
    /// se nepocitaji, aby vypis necekal na cteni seznamu ze vsech archivu. Blokuje.
    pub fn manifest_summary(&self) -> String {
        let learned = self
            .learned
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .keys
            .clone();
        let mut manifest = Manifest::default();
        for (at, key) in self.seed.iter().chain(&learned).enumerate() {
            if at == self.seed_before {
                manifest.before = manifest.entries.len();
            }
            self.add(&mut manifest, key);
        }
        if self.seed_before >= self.seed.len() + learned.len() {
            manifest.before = manifest.entries.len();
        }
        let source = match (self.seed.is_empty(), learned.len()) {
            (true, 0) => {
                "; seznam u stranky chybi (zasoba.txt), klient cte kazdy soubor zvlast".to_owned()
            }
            (true, n) => format!("; seznam u stranky chybi (zasoba.txt), {n} souboru nauceno"),
            (false, 0) => String::new(),
            (false, n) => format!("; {n} souboru nauceno nad seznam u stranky"),
        };
        format!("{}{source}", manifest.summary())
    }

    fn add(&self, manifest: &mut Manifest, key: &str) {
        match self.stat(key) {
            Some((size, tag)) => manifest.entries.push((key.to_owned(), size, tag)),
            None => manifest.missing.push(key.to_owned()),
        }
    }

    /// Klient se zeptal na soubor `key` zvlast: v zasobe ho tedy nemel. Priste v ni bude.
    fn learn(&self, key: String) {
        let mut learned = self.learned.lock().unwrap_or_else(PoisonError::into_inner);
        if learned.known.contains(&key) {
            return;
        }
        if learned.keys.len() >= MAX_LEARNED {
            if !learned.warned {
                learned.warned = true;
                eprintln!(
                    "zasoba: naucenych souboru je {MAX_LEARNED}, dalsi si server nezapamatuje. \
                     Prenes je do seznamu u stranky (web/zasoba_pridej.sh) a {LEARNED_FILE} smaz."
                );
            }
            return;
        }
        if let Some(file) = &mut learned.file {
            if let Err(e) = writeln!(file, "{key}") {
                eprintln!("zasoba: {LEARNED_FILE} nejde zapsat: {e}");
                learned.file = None;
            }
        }
        learned.known.insert(key.clone());
        learned.keys.push(key);
    }

    /// Velikost a znacka souboru `key`, nebo `None`, kdyz neni. Blokuje.
    fn stat(&self, key: &str) -> Option<(u64, String)> {
        match source(key)? {
            Source::Index => {
                let body = self.files.index_json()?;
                Some((body.len() as u64, content_tag(&body)))
            }
            Source::Locale => {
                let body = self.files.locale_json();
                Some((body.len() as u64, content_tag(body.as_bytes())))
            }
            Source::Data(name) => self.files.stat(&name),
            Source::List(rel) => {
                let body = loose::list_json(&self.roots, rel)?;
                Some((body.len() as u64, content_tag(body.as_bytes())))
            }
            Source::Hd(rel) => {
                let meta = std::fs::metadata(loose::resolve(&self.roots, rel)?).ok()?;
                if !meta.is_file() {
                    return None;
                }
                let changed = meta
                    .modified()
                    .ok()
                    .and_then(|at| at.duration_since(UNIX_EPOCH).ok())
                    .map_or(0, |d| d.as_millis());
                Some((meta.len(), format!("{changed:x}")))
            }
        }
    }

    /// Bajty souboru `key`, jak by je vydal dotaz na nej. Blokuje.
    fn read(&self, key: &str) -> Option<Vec<u8>> {
        match source(key)? {
            Source::Index => self.files.index_json().map(|body| body.to_vec()),
            Source::Locale => Some(self.files.locale_json().into_bytes()),
            Source::Data(name) => self.files.read(&name),
            Source::List(rel) => loose::list_json(&self.roots, rel).map(String::into_bytes),
            Source::Hd(rel) => {
                let path = loose::resolve(&self.roots, rel).filter(|p| p.is_file())?;
                std::fs::read(path).ok()
            }
        }
    }

    /// Co klient potrebuje, podle toho, co ted na serveru je. Blokuje.
    pub fn manifest(&self) -> Manifest {
        let learned = self
            .learned
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .keys
            .clone();
        let mut manifest = Manifest::default();
        // Seznam jmen a jazyk cte klient jako prvni a v zadnem seznamu nejsou.
        self.add(&mut manifest, INDEX_KEY);
        self.add(&mut manifest, LOCALE_KEY);
        for key in &self.seed[..self.seed_before] {
            self.add(&mut manifest, key);
        }
        manifest.before = manifest.entries.len();
        for key in self.seed[self.seed_before..].iter().chain(&learned) {
            self.add(&mut manifest, key);
        }
        manifest
    }

    /// Posle soubory `keys` do `tx` jako proud zaznamu. Vraci, kolik souboru a bajtu odeslo;
    /// skonci driv, kdyz druha strana prestala cist. Blokuje.
    fn pack(&self, keys: &[String], tx: &tokio::sync::mpsc::Sender<Bytes>) -> (usize, u64) {
        let mut batch: Vec<u8> = Vec::new();
        let (mut count, mut total) = (0, 0u64);
        for (index, key) in keys.iter().enumerate() {
            let bytes = self
                .read(key)
                .filter(|b| (b.len() as u64) < u64::from(MISSING));
            let len = bytes.as_ref().map_or(MISSING, |b| b.len() as u32);
            batch.extend_from_slice(&(index as u32).to_le_bytes());
            batch.extend_from_slice(&len.to_le_bytes());
            let Some(bytes) = bytes else {
                continue;
            };
            count += 1;
            total += bytes.len() as u64;
            let big = bytes.len() >= BATCH;
            if !big {
                batch.extend_from_slice(&bytes);
            }
            if (big || batch.len() >= BATCH)
                && tx
                    .blocking_send(Bytes::from(std::mem::take(&mut batch)))
                    .is_err()
            {
                return (count, total);
            }
            if big && tx.blocking_send(Bytes::from(bytes)).is_err() {
                return (count, total);
            }
        }
        if !batch.is_empty() {
            let _ = tx.blocking_send(Bytes::from(batch));
        }
        (count, total)
    }
}

/// Klice ze zadosti `{"chci":[...]}`.
fn wanted(body: &[u8]) -> Option<Vec<String>> {
    let value: serde_json::Value = serde_json::from_slice(body).ok()?;
    let list = value.get("chci")?.as_array()?;
    if list.len() > MAX_WANTED {
        return None;
    }
    list.iter()
        .map(|key| key.as_str().map(str::to_owned))
        .collect()
}

async fn manifest(State(zasoba): State<Arc<Zasoba>>) -> Response {
    match tokio::task::spawn_blocking(move || zasoba.manifest().json()).await {
        Ok(body) => (
            [
                (header::CONTENT_TYPE, "application/json"),
                (header::CACHE_CONTROL, "no-store"),
            ],
            body,
        )
            .into_response(),
        Err(e) => {
            eprintln!("zasoba: uloha seznamu spadla: {e}");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

async fn pack(State(zasoba): State<Arc<Zasoba>>, body: Bytes) -> Response {
    let Some(keys) = wanted(&body) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    // Par kusu dopredu: cteni z archivu nebezi naprazdno, kdyz klient stiha, a pamet neroste,
    // kdyz nestiha.
    let (tx, rx) = tokio::sync::mpsc::channel::<Bytes>(8);
    tokio::task::spawn_blocking(move || {
        let started = Instant::now();
        let (count, total) = zasoba.pack(&keys, &tx);
        eprintln!(
            "[{}] zasoba: {count} z {} souboru, {} MB za {:.1} s",
            crate::stamp(),
            keys.len(),
            (total + (1 << 19)) >> 20,
            started.elapsed().as_secs_f32()
        );
    });
    (
        [
            (header::CONTENT_TYPE, "application/octet-stream"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        Body::from_stream(Chunks(rx)),
    )
        .into_response()
}

/// Kusy proudu z ulohy, ktera cte soubory. Po konci vraci `None` porad: vrstva komprese se po
/// poslednim kusu zepta jeste jednou.
struct Chunks(tokio::sync::mpsc::Receiver<Bytes>);

impl futures_util::Stream for Chunks {
    type Item = Result<Bytes, std::convert::Infallible>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.0.poll_recv(cx).map(|chunk| chunk.map(Ok))
    }
}

pub fn router(zasoba: Arc<Zasoba>) -> Router {
    Router::new()
        .route("/data/__zasoba", get(manifest).post(pack))
        .layer(DefaultBodyLimit::max(MAX_BODY))
        // Proud i seznam se bali za behu: v proudu jsou vedle textur i tabulky a skripty.
        .layer(CompressionLayer::new())
        .layer(SetResponseHeaderLayer::overriding(
            HeaderName::from_static("cross-origin-resource-policy"),
            HeaderValue::from_static("same-origin"),
        ))
        .with_state(zasoba)
}

/// Vrstva nad `/data` a `/hd`: dotaz na jeden soubor znamena, ze ho klient v zasobe nemel (nebo
/// ze nevedel, ze neni). Server si klic zapamatuje a priste ho do zasoby da.
pub async fn learn(State(zasoba): State<Arc<Zasoba>>, req: Request, next: Next) -> Response {
    let key = matches!(*req.method(), Method::GET | Method::HEAD)
        .then(|| key_of(req.uri().path()))
        .flatten();
    let response = next.run(req).await;
    if let Some(key) = key {
        if matches!(response.status(), StatusCode::OK | StatusCode::NOT_FOUND) {
            zasoba.learn(key);
        }
    }
    response
}

#[cfg(test)]
mod tests;
