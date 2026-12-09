//! Prihlaseni pro kamarady (`--auth`). Bez nej server data hry nevyda: vsechno krome prihlasovaci
//! stranky a tri adres `/api` chce platne sezeni.
//!
//! - **Ucet** je herni ucet. Jmeno a heslo z formulare se overi skutecnym prihlasenim SRP6 u
//!   prihlasovaciho serveru hry ([`srp_verifier`]); server stranky zadna hesla nezna, neuklada a
//!   nevypisuje.
//! - **Sezeni** je nahodny klic (256 bitu) v cookie `HttpOnly; SameSite=Strict` (pod HTTPS i
//!   `Secure` a s predponou `__Host-`). Sezeni drzi server v pameti: bez dotazu vyprsi po
//!   [`SESSION_IDLE`], dokud ale bezi spojeni do hry (`/ws`), nevyprsi. Restart serveru vsechna
//!   sezeni zrusi.
//! - **Hadani hesla** brzdi [`Limits`]: kazdy [`LOCK_EVERY`]. spatny pokus adresu zamkne, poprve
//!   na [`LOCK_FIRST`], pak pokazde na [`LOCK_NEXT`]; jedna adresa smi mit rozbehnuty jen jeden
//!   pokus a vsechny adresy dohromady jen [`GLOBAL_FAILS`] spatnych pokusu za [`GLOBAL_WINDOW`].
//! - **Cizi stranky**: dotaz s hlavickou `Origin` musi prijit ze stranky tohoto serveru a `/ws`
//!   ji mit musi, takze jina stranka v prohlizeci hrace nemuze jeho sezeni pouzit. Bez prihlaseni
//!   (zkousky na tomto pocitaci) se navic kontroluje `Host`, aby data neprecetla stranka, jejiz
//!   jmeno se prelozi na 127.0.0.1.

use std::collections::{HashMap, HashSet, VecDeque};
use std::net::IpAddr;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use axum::body::Bytes;
use axum::extract::{ConnectInfo, DefaultBodyLimit, Request, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use ring::rand::SecureRandom;

use crate::allow;
use crate::listen::ClientAddr;

/// Sezeni bez dotazu a bez spojeni do hry vyprsi po teto dobe.
const SESSION_IDLE: Duration = Duration::from_secs(12 * 3600);
/// Nejvic sezeni najednou; pri prekroceni ustoupi to nejdele necinne.
const MAX_SESSIONS: usize = 256;
/// Nejvic soucasnych spojeni do hry na jedno sezeni (klient potrebuje dve, tretim je obnova).
const MAX_LIVE: u32 = 6;

/// Kazdy tolikaty spatny pokus z jedne adresy ji zamkne: treti, sesty, devaty...
const LOCK_EVERY: u32 = 3;
/// Prvni zamceni adresy (po tretim spatnem pokusu).
const LOCK_FIRST: Duration = Duration::from_secs(2 * 60);
/// Kazde dalsi zamceni (po sestem, devatem... spatnem pokusu).
const LOCK_NEXT: Duration = Duration::from_secs(15 * 60);
/// Po teto dobe bez spatneho pokusu se adrese pocitadlo vynuluje.
const FORGET_AFTER: Duration = Duration::from_secs(30 * 60);
/// Strop pro vsechny adresy dohromady: [`GLOBAL_FAILS`] spatnych pokusu za [`GLOBAL_WINDOW`].
const GLOBAL_WINDOW: Duration = Duration::from_secs(5 * 60);
const GLOBAL_FAILS: usize = 40;
/// Kolik adres s pocitadlem si server pamatuje, nez stare zahodi.
const MAX_TRACKED: usize = 4096;

/// Jak dlouho smi trvat overeni u prihlasovaciho serveru.
const VERIFY_TIMEOUT: Duration = Duration::from_secs(12);
/// Kolik overeni bezi najednou.
const VERIFY_SLOTS: usize = 4;
/// Nejvetsi telo dotazu na `/api`.
const MAX_BODY: usize = 1024;
/// Nejdelsi jmeno i heslo, ktere hra prijme (`benilla_srp::NormalizedString`).
const MAX_CREDENTIAL: usize = 16;

/// Adresy, ktere jdou i bez sezeni: prihlasovaci stranka a jeji tri dotazy.
const OPEN_PATHS: [&str; 10] = [
    "/",
    "/index.html",
    "/api/session",
    "/api/login",
    "/api/logout",
    // Zadost o ucet a jeji schvaleni odkazem z e-mailu (`ucty`): zadatel ucet jeste nema a spravce
    // se prokazuje klicem z odkazu. Stranka spravy sama nic neprozradi, data ji da az `/api/sprava`
    // se sezenim spravce.
    "/api/registrace",
    "/api/zadost",
    "/zadost.html",
    "/sprava.html",
    // Logo hry na prihlasovaci strance.
    "/logo.webp",
];

/// Vysledek overeni jmena a hesla.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Prihlasovaci server ucet a heslo prijal.
    Ok,
    /// Nezname jmeno, spatne heslo, nebo zablokovany ucet.
    Wrong,
    /// Prihlasovaci server neodpovedel nebo odpovedel necim, co neni o hesle.
    Unavailable,
}

/// Overeni jmena a hesla. Blokuje (sitove spojeni), vola se mimo vlakna behoveho prostredi.
pub type Verifier = Arc<dyn Fn(&str, &str) -> Verdict + Send + Sync>;

/// Overeni skutecnym prihlasenim u prihlasovaciho serveru hry: stejna vymena SRP6, jakou dela
/// klient, takze heslo po siti k hernimu serveru nejde a server stranky nepotrebuje databazi.
pub fn srp_verifier(upstream: &str, port: u16) -> Verifier {
    let address = format!("{upstream}:{port}");
    Arc::new(
        move |user, pass| match benilla_protocol::logon(&address, user, pass) {
            Ok(_) => Verdict::Ok,
            Err(e) => match e.downcast_ref::<benilla_protocol::AuthReject>() {
                // 0x03 zablokovany ucet, 0x04 nezname jmeno, 0x05 spatne heslo, 0x0c pozastaveny ucet.
                Some(reject) if matches!(reject.code, 0x03 | 0x04 | 0x05 | 0x0c) => Verdict::Wrong,
                Some(reject) => {
                    eprintln!(
                        "{} prihlaseni: prihlasovaci server {address} odmitl s kodem {:#04x}",
                        crate::stamp(),
                        reject.code
                    );
                    Verdict::Unavailable
                }
                None => {
                    eprintln!(
                        "{} prihlaseni: prihlasovaci server {address} neodpovida: {e:#}",
                        crate::stamp()
                    );
                    Verdict::Unavailable
                }
            },
        },
    )
}

/// Jmeno nebo heslo, ktere hra muze znat: 1 az 16 znaku ASCII bez ridicich.
fn valid_credential(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= MAX_CREDENTIAL
        && text.bytes().all(|b| b.is_ascii() && !b.is_ascii_control())
}

/// `{"user": "...", "pass": "..."}`.
fn credentials(body: &[u8]) -> Option<(String, String)> {
    let value: serde_json::Value = serde_json::from_slice(body).ok()?;
    let user = value.get("user")?.as_str()?.trim().to_owned();
    let pass = value.get("pass")?.as_str()?.to_owned();
    Some((user, pass))
}

// --- sezeni ---------------------------------------------------------------------------------------

struct Session {
    user: Arc<str>,
    seen: Instant,
    /// Kolik spojeni do hry (`/ws`) na sezeni prave bezi.
    live: u32,
}

#[derive(Default)]
struct Sessions {
    map: HashMap<Arc<str>, Session>,
}

impl Sessions {
    fn expired(session: &Session, now: Instant) -> bool {
        session.live == 0 && now.saturating_duration_since(session.seen) >= SESSION_IDLE
    }

    fn purge(&mut self, now: Instant) {
        self.map.retain(|_, s| !Self::expired(s, now));
    }

    fn open(&mut self, token: Arc<str>, user: Arc<str>, now: Instant) {
        self.purge(now);
        while self.map.len() >= MAX_SESSIONS {
            // Ustoupi nejdele necinne sezeni; sezeni se spojenim do hry az jako posledni.
            let Some(oldest) = self
                .map
                .iter()
                .min_by_key(|(_, s)| (s.live > 0, s.seen))
                .map(|(t, _)| Arc::clone(t))
            else {
                break;
            };
            self.map.remove(&oldest);
        }
        self.map.insert(
            token,
            Session {
                user,
                seen: now,
                live: 0,
            },
        );
    }

    /// Jmeno uctu platneho sezeni; dotaz sezeni prodluzuje.
    fn user(&mut self, token: &str, now: Instant) -> Option<Arc<str>> {
        if self.map.get(token).is_some_and(|s| Self::expired(s, now)) {
            self.map.remove(token);
        }
        let session = self.map.get_mut(token)?;
        session.seen = now;
        Some(Arc::clone(&session.user))
    }

    fn close(&mut self, token: &str) -> Option<Arc<str>> {
        self.map.remove(token).map(|s| s.user)
    }

    /// Zapocita dalsi spojeni do hry; `false`, kdyz sezeni neni nebo uz jich ma [`MAX_LIVE`].
    fn hold(&mut self, token: &str, now: Instant) -> bool {
        match self.map.get_mut(token) {
            Some(s) if s.live < MAX_LIVE => {
                s.live += 1;
                s.seen = now;
                true
            }
            _ => false,
        }
    }

    fn release(&mut self, token: &str, now: Instant) {
        if let Some(s) = self.map.get_mut(token) {
            s.live = s.live.saturating_sub(1);
            s.seen = now;
        }
    }
}

// --- brzda hadani hesla -----------------------------------------------------------------------------

struct Fails {
    count: u32,
    last: Instant,
    locked_until: Option<Instant>,
}

/// Proc ted adresa prihlaseni zkusit nesmi.
#[derive(Debug, PartialEq, Eq)]
enum Refusal {
    /// Zamceno; za jak dlouho to pujde znovu.
    Locked(Duration),
    /// Z teto adresy uz jeden pokus bezi.
    Busy,
}

#[derive(Default)]
struct Limits {
    ips: HashMap<IpAddr, Fails>,
    /// Casy poslednich spatnych pokusu ze vsech adres.
    recent: VecDeque<Instant>,
    /// Adresy, ze kterych prave bezi overeni.
    busy: HashSet<IpAddr>,
}

impl Limits {
    /// Smi adresa zkusit prihlaseni? Kdyz ano, je od ted "zaneprazdnena", dokud neprijde [`end`].
    ///
    /// [`end`]: Limits::end
    fn begin(&mut self, ip: IpAddr, now: Instant) -> Result<(), Refusal> {
        if let Some(until) = self.ips.get(&ip).and_then(|f| f.locked_until) {
            if until > now {
                return Err(Refusal::Locked(until - now));
            }
        }
        while self
            .recent
            .front()
            .is_some_and(|t| now.saturating_duration_since(*t) >= GLOBAL_WINDOW)
        {
            self.recent.pop_front();
        }
        if self.recent.len() >= GLOBAL_FAILS {
            let oldest = self.recent.front().copied().unwrap_or(now);
            let wait = GLOBAL_WINDOW.saturating_sub(now.saturating_duration_since(oldest));
            return Err(Refusal::Locked(wait.max(Duration::from_secs(1))));
        }
        if !self.busy.insert(ip) {
            return Err(Refusal::Busy);
        }
        Ok(())
    }

    /// Konec pokusu. Po spatnem pokusu vraci, na jak dlouho se adresa zamkla (pokud se zamkla).
    fn end(&mut self, ip: IpAddr, now: Instant, verdict: Verdict) -> Option<Duration> {
        self.busy.remove(&ip);
        match verdict {
            Verdict::Ok => {
                self.ips.remove(&ip);
                None
            }
            Verdict::Unavailable => None,
            Verdict::Wrong => {
                self.recent.push_back(now);
                if self.ips.len() >= MAX_TRACKED {
                    self.ips
                        .retain(|_, f| now.saturating_duration_since(f.last) < FORGET_AFTER);
                }
                let fails = self.ips.entry(ip).or_insert(Fails {
                    count: 0,
                    last: now,
                    locked_until: None,
                });
                if now.saturating_duration_since(fails.last) >= FORGET_AFTER {
                    fails.count = 0;
                }
                fails.count += 1;
                fails.last = now;
                if fails.count % LOCK_EVERY != 0 {
                    return None;
                }
                let lock = if fails.count == LOCK_EVERY {
                    LOCK_FIRST
                } else {
                    LOCK_NEXT
                };
                fails.locked_until = Some(now + lock);
                Some(lock)
            }
        }
    }

    /// Kolikaty spatny pokus v rade adresa prave udelala.
    fn count(&self, ip: IpAddr) -> u32 {
        self.ips.get(&ip).map_or(0, |f| f.count)
    }
}

// --- stav ---------------------------------------------------------------------------------------------

#[derive(Default)]
struct Inner {
    sessions: Sessions,
    limits: Limits,
}

/// Prihlaseni a sezeni; jeden kus pro cely server.
pub struct Auth {
    enabled: bool,
    /// Server bezi pod HTTPS: cookie dostane `Secure` a predponu `__Host-`.
    secure: bool,
    verify: Verifier,
    inner: Mutex<Inner>,
    slots: Arc<tokio::sync::Semaphore>,
    rng: ring::rand::SystemRandom,
    /// Server umi prijimat zadosti o ucet (`--ucty`): stranka nabidne registraci.
    registration: std::sync::atomic::AtomicBool,
}

/// Dotaz s platnym sezenim; branou vlozeny do dotazu pro dalsi zpracovani (`/ws`).
#[derive(Clone)]
pub struct Granted {
    token: Arc<str>,
}

/// Bezici spojeni do hry: dokud zije, sezeni nevyprsi.
pub struct Hold {
    auth: Arc<Auth>,
    token: Arc<str>,
}

impl Drop for Hold {
    fn drop(&mut self) {
        self.auth
            .lock()
            .sessions
            .release(&self.token, Instant::now());
    }
}

impl Auth {
    pub fn new(enabled: bool, secure: bool, verify: Verifier) -> Arc<Self> {
        Arc::new(Self {
            enabled,
            secure,
            verify,
            inner: Mutex::default(),
            slots: Arc::new(tokio::sync::Semaphore::new(VERIFY_SLOTS)),
            rng: ring::rand::SystemRandom::new(),
            registration: std::sync::atomic::AtomicBool::new(false),
        })
    }

    /// Od ted stranka nabizi registraci (`/api/session` rekne `registrace: true`).
    pub fn offer_registration(&self) {
        self.registration
            .store(true, std::sync::atomic::Ordering::Relaxed);
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn cookie_name(&self) -> &'static str {
        if self.secure {
            "__Host-hd_sezeni"
        } else {
            "hd_sezeni"
        }
    }

    fn cookie_attributes(&self) -> &'static str {
        if self.secure {
            "Path=/; HttpOnly; SameSite=Strict; Secure"
        } else {
            "Path=/; HttpOnly; SameSite=Strict"
        }
    }

    /// Novy klic sezeni: 32 nahodnych bajtu sestnactkove.
    fn new_token(&self) -> Option<Arc<str>> {
        let mut bytes = [0u8; 32];
        self.rng.fill(&mut bytes).ok()?;
        let mut text = String::with_capacity(64);
        for b in bytes {
            text.push_str(&format!("{b:02x}"));
        }
        Some(text.into())
    }

    /// Klic sezeni z cookie dotazu, pokud vypada jako nas.
    fn token_of<'a>(&self, headers: &'a HeaderMap) -> Option<&'a str> {
        cookie(headers, self.cookie_name())
            .filter(|t| t.len() == 64 && t.bytes().all(|b| b.is_ascii_hexdigit()))
    }

    /// Jmeno uctu, pokud dotaz nese platne sezeni.
    pub(crate) fn session_user(&self, headers: &HeaderMap) -> Option<(Arc<str>, Arc<str>)> {
        let token = self.token_of(headers)?;
        let user = self.lock().sessions.user(token, Instant::now())?;
        Some((Arc::from(token), user))
    }

    /// Zapocita spojeni do hry k sezeni dotazu. `None`: sezeni mezitim skoncilo, nebo uz ma
    /// spojeni prilis.
    pub fn hold(self: &Arc<Self>, granted: &Granted) -> Option<Hold> {
        let held = self.lock().sessions.hold(&granted.token, Instant::now());
        held.then(|| Hold {
            auth: Arc::clone(self),
            token: Arc::clone(&granted.token),
        })
    }

    /// Overi jmeno a heslo mimo vlakna behoveho prostredi, nejvys [`VERIFY_SLOTS`] najednou.
    async fn check(&self, user: String, pass: String) -> Verdict {
        let slots = Arc::clone(&self.slots);
        let verify = Arc::clone(&self.verify);
        let job = async move {
            let permit = slots.acquire_owned().await.ok()?;
            tokio::task::spawn_blocking(move || {
                let _permit = permit;
                verify(&user, &pass)
            })
            .await
            .ok()
        };
        match tokio::time::timeout(VERIFY_TIMEOUT, job).await {
            Ok(Some(verdict)) => verdict,
            _ => Verdict::Unavailable,
        }
    }
}

// --- hlavicky ---------------------------------------------------------------------------------------

/// Hodnota cookie `name` z hlavicek dotazu.
fn cookie<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find_map(|(k, v)| (k.trim() == name).then_some(v.trim()))
}

/// Prisel dotaz ze stranky tohoto serveru? `Origin` (kdyz je) musi mit stejnou adresu a port jako
/// `Host`. Prohlizec ho posila u `POST` a u WebSocketu; `required` rika, ze bez nej dotaz neprojde.
fn origin_ok(origin: Option<&str>, host: Option<&str>, required: bool) -> bool {
    let Some(origin) = origin else {
        return !required;
    };
    let authority = origin
        .strip_prefix("https://")
        .or_else(|| origin.strip_prefix("http://"));
    match (authority, host) {
        (Some(authority), Some(host)) => authority.eq_ignore_ascii_case(host),
        _ => false,
    }
}

/// Je `Host` tento pocitac (`127.0.0.1`, `localhost`, `[::1]`, s portem nebo bez)?
fn host_is_local(host: &str) -> bool {
    let name = match host.strip_prefix('[') {
        Some(rest) => rest.split_once(']').map_or("", |(name, _)| name),
        None => host.rsplit_once(':').map_or(host, |(name, _)| name),
    };
    name.eq_ignore_ascii_case("localhost")
        || name.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

pub(crate) fn json(status: StatusCode, body: serde_json::Value) -> Response {
    (
        status,
        [
            (header::CONTENT_TYPE, "application/json"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        body.to_string(),
    )
        .into_response()
}

fn with_cookie(mut response: Response, cookie: &str) -> Response {
    if let Ok(value) = HeaderValue::from_str(cookie) {
        response.headers_mut().insert(header::SET_COOKIE, value);
    }
    response
}

// --- brana a `/api` ---------------------------------------------------------------------------------

/// Brana pred celym serverem: kontrola puvodu dotazu a (s `--auth`) sezeni.
pub async fn gate(State(auth): State<Arc<Auth>>, mut req: Request, next: Next) -> Response {
    let headers = req.headers();
    let host = headers.get(header::HOST).and_then(|v| v.to_str().ok());
    let origin = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok());
    let path = req.uri().path();
    if !origin_ok(origin, host, path.starts_with("/ws/")) {
        return StatusCode::FORBIDDEN.into_response();
    }
    if !auth.enabled {
        // Bez prihlaseni server vydava data jen tomuto pocitaci. Stranku z jineho jmena, ktere
        // se prelozi na 127.0.0.1, zastavi kontrola `Host`.
        if !host.is_some_and(host_is_local) {
            return StatusCode::FORBIDDEN.into_response();
        }
        return next.run(req).await;
    }
    if OPEN_PATHS.contains(&path) {
        return next.run(req).await;
    }
    match auth.session_user(req.headers()) {
        Some((token, _user)) => {
            req.extensions_mut().insert(Granted { token });
            next.run(req).await
        }
        None => (
            StatusCode::UNAUTHORIZED,
            [(header::CACHE_CONTROL, "no-store")],
        )
            .into_response(),
    }
}

pub fn router(auth: Arc<Auth>) -> Router {
    Router::new()
        .route("/api/session", get(session))
        .route("/api/login", post(login))
        .route("/api/logout", post(logout))
        .layer(DefaultBodyLimit::max(MAX_BODY))
        .with_state(auth)
}

/// `GET /api/session`: co ma stranka udelat. `auth: false` je server pro zkousky na tomto
/// pocitaci (stranka spusti klienta hned a smi brat prihlaseni z adresy); `auth: true` chce
/// formular. `user` je jmeno uctu platneho sezeni.
async fn session(State(auth): State<Arc<Auth>>, headers: HeaderMap) -> Response {
    let user = auth.session_user(&headers).map(|(_, user)| user);
    json(
        StatusCode::OK,
        serde_json::json!({
            "auth": auth.enabled,
            "dev": !auth.enabled,
            "user": user.as_deref(),
            "registrace": auth
                .registration
                .load(std::sync::atomic::Ordering::Relaxed),
        }),
    )
}

/// `POST /api/login` s `{"user","pass"}`: overi ucet u prihlasovaciho serveru a zalozi sezeni.
async fn login(
    State(auth): State<Arc<Auth>>,
    ConnectInfo(ClientAddr(peer)): ConnectInfo<ClientAddr>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if !auth.enabled {
        return json(
            StatusCode::NOT_FOUND,
            serde_json::json!({ "error": "disabled" }),
        );
    }
    // Jen JSON: formular z cizi stranky ho bez svoleni serveru poslat neumi.
    if !is_json(&headers) {
        return json(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            serde_json::json!({ "error": "format" }),
        );
    }
    let Some((user, pass)) = credentials(&body) else {
        return json(
            StatusCode::BAD_REQUEST,
            serde_json::json!({ "error": "format" }),
        );
    };
    if !valid_credential(&user) || !valid_credential(&pass) {
        // Takove jmeno ani heslo hra mit nemuze; neni co overovat ani pocitat.
        return json(
            StatusCode::UNAUTHORIZED,
            serde_json::json!({ "error": "credentials" }),
        );
    }

    let ip = allow::canonical(peer.ip());
    let begun = auth.lock().limits.begin(ip, Instant::now());
    match begun {
        Ok(()) => {}
        Err(Refusal::Busy) => {
            return json(
                StatusCode::TOO_MANY_REQUESTS,
                serde_json::json!({ "error": "busy" }),
            );
        }
        Err(Refusal::Locked(wait)) => return locked(wait),
    }

    // Overeni bezi jako vlastni uloha: dobehne a zapocita se, i kdyz klient dotaz zavre.
    let task = tokio::spawn({
        let auth = Arc::clone(&auth);
        let user = user.clone();
        async move {
            let verdict = auth.check(user, pass).await;
            let mut inner = auth.lock();
            let lock = inner.limits.end(ip, Instant::now(), verdict);
            (verdict, lock, inner.limits.count(ip))
        }
    });
    let Ok((verdict, lock, count)) = task.await else {
        auth.lock().limits.busy.remove(&ip);
        return json(
            StatusCode::INTERNAL_SERVER_ERROR,
            serde_json::json!({ "error": "server" }),
        );
    };

    match verdict {
        Verdict::Ok => {
            let Some(token) = auth.new_token() else {
                return json(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    serde_json::json!({ "error": "server" }),
                );
            };
            let name: Arc<str> = user.to_ascii_uppercase().into();
            {
                let mut inner = auth.lock();
                // Nove prihlaseni nahrazuje sezeni, se kterym dotaz prisel.
                if let Some(old) = auth.token_of(&headers) {
                    inner.sessions.close(old);
                }
                inner
                    .sessions
                    .open(Arc::clone(&token), Arc::clone(&name), Instant::now());
            }
            eprintln!("{} prihlaseni: {name} z {ip}", crate::stamp());
            with_cookie(
                json(
                    StatusCode::OK,
                    serde_json::json!({ "ok": true, "user": &*name }),
                ),
                &format!(
                    "{}={token}; {}",
                    auth.cookie_name(),
                    auth.cookie_attributes()
                ),
            )
        }
        Verdict::Wrong => {
            // Jmeno se nevypisuje: do pole pro jmeno se obcas omylem napise heslo.
            match lock {
                Some(lock) => eprintln!(
                    "{} prihlaseni: {count}. spatny pokus z {ip}, adresa zamcena na {} s",
                    crate::stamp(),
                    lock.as_secs()
                ),
                None => eprintln!(
                    "{} prihlaseni: {count}. spatny pokus z {ip}",
                    crate::stamp()
                ),
            }
            // Stejna odpoved pro nezname jmeno i spatne heslo.
            json(
                StatusCode::UNAUTHORIZED,
                serde_json::json!({
                    "error": "credentials",
                    "wait": lock.map(|l| l.as_secs()),
                }),
            )
        }
        Verdict::Unavailable => json(
            StatusCode::SERVICE_UNAVAILABLE,
            serde_json::json!({ "error": "server" }),
        ),
    }
}

/// Je telo dotazu JSON? Formular z cizi stranky ho bez svoleni serveru poslat neumi.
pub(crate) fn is_json(headers: &HeaderMap) -> bool {
    headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| {
            v.trim_start()
                .to_ascii_lowercase()
                .starts_with("application/json")
        })
}

pub(crate) fn locked(wait: Duration) -> Response {
    let secs = wait.as_secs().max(1);
    let mut response = json(
        StatusCode::TOO_MANY_REQUESTS,
        serde_json::json!({ "error": "locked", "wait": secs }),
    );
    if let Ok(value) = HeaderValue::from_str(&secs.to_string()) {
        response.headers_mut().insert(header::RETRY_AFTER, value);
    }
    response
}

/// `POST /api/logout`: zrusi sezeni dotazu a smaze cookie.
async fn logout(State(auth): State<Arc<Auth>>, headers: HeaderMap) -> Response {
    if let Some(token) = auth.token_of(&headers) {
        if let Some(user) = auth.lock().sessions.close(token) {
            eprintln!("{} odhlaseni: {user}", crate::stamp());
        }
    }
    with_cookie(
        json(StatusCode::OK, serde_json::json!({ "ok": true })),
        &format!(
            "{}=; {}; Max-Age=0",
            auth.cookie_name(),
            auth.cookie_attributes()
        ),
    )
}

#[cfg(test)]
mod tests;
