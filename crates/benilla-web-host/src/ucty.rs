//! Zadosti o ucet a sprava uctu (`--ucty <soubor s nastavenim>`).
//!
//! - **Zadost**: formular na prihlasovaci strance posle jmeno, heslo a e-mail (`POST
//!   /api/registrace`). Z hesla se hned spocita sul a overovac SRP6 a heslo se zahodi; v databazi
//!   ani ve vypisech neni. Zadost ceka v tabulce `hd_web_zadost` a spravcum o ni prijde e-mail.
//! - **Schvaleni**: odkaz v e-mailu nese nahodny klic (v databazi je jen jeho otisk) a vede na
//!   stranku `zadost.html`. Ta zadost ukaze a schvali nebo zamitne ji az tlacitko (`POST
//!   /api/zadost`): postovni servery odkazy z e-mailu samy otviraji a pouhe otevreni tak nesmi nic
//!   rozhodnout. Schvalenim vznikne herni ucet.
//! - **Omezeni**: jeden e-mail smi mit jednu zadost a jeden ucet. Pocet zadosti za cas je omezen
//!   celkove i z jedne adresy a adresy a e-maily jdou odmitat podle pravidel (`hd_web_filtr`).
//!   Limity i pravidla meni spravce na strance spravy; plati hned.
//! - **Sprava** (`sprava.html`, `/api/sprava/*`): jen pro sezeni herniho uctu s pravy spravce hry
//!   (uroven 3). Zadosti, ucty se statistikami her, pravidla a limity.
//!
//! - **E-mail spravce**: ucet s pravy spravce musi mit e-mail, protoze na e-maily techto uctu
//!   chodi zpravy o zadostech (a k nim na adresy `spravci` z nastaveni). Spravce bez e-mailu ho
//!   stranka necha zadat hned po prihlaseni (`GET /api/ucet`, `POST /api/ucet/email`).
//!
//! - **Feedback**: text, ktery hrac posle z okna Feedback ve hre nebo v menu, uklada hra do
//!   tabulky `hd_feedback` databaze postav (modul serveru, `hd_feedback.cpp`). Sprava ho ukaze
//!   a spravce mu nastavi stav a poznamku nebo ho smaze (`POST /api/sprava/feedback`).
//!
//! Databaze je databaze hry: tabulky `hd_web_*` si server zalozi sam v databazi uctu. Tabulku
//! `hd_feedback` zaklada hra; dokud ji herni server nema, sprava feedback neukazuje.

use std::collections::{HashMap, VecDeque};
use std::net::IpAddr;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};
use axum::body::Bytes;
use axum::extract::{ConnectInfo, DefaultBodyLimit, RawQuery, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::Router;
use benilla_srp::NormalizedString;
use lettre::message::Mailbox;
use mysql_async::prelude::Queryable;
use mysql_async::{Conn, OptsBuilder, Pool, TxOpts};
use ring::rand::SecureRandom;
use serde_json::{json as j, Value};

use crate::allow;
use crate::auth::{is_json, json, locked, Auth};
use crate::listen::ClientAddr;
use crate::posta::{Posta, Smtp};

/// Nejvetsi telo dotazu.
const MAX_BODY: usize = 1024;
/// Uroven uctu, od ktere je hrac spravce hry.
const ADMIN_LEVEL: u32 = 3;
/// Brzda formulare nezavisla na nastaveni: tolik pokusu (i odmitnutych) smi adresa poslat za
/// [`ATTEMPT_WINDOW`]. Zkouseni, ktera jmena a e-maily uz existuji, tak jde jen pomalu.
const ATTEMPTS: usize = 8;
const ATTEMPT_WINDOW: Duration = Duration::from_secs(10 * 60);
const MAX_TRACKED: usize = 4096;
const MAX_EMAIL: usize = 100;
/// Stavy feedbacku, ktere spravce nastavuje (sloupec `state` tabulky `hd_feedback`); novy
/// feedback zapise hra jako `novy`.
const FEEDBACK_STATES: [&str; 5] = ["novy", "precteny", "backlog", "vyrizeno", "zamitnuto"];
/// Nejdelsi poznamka spravce k feedbacku ve znacich; i s diakritikou se vejde do [`MAX_BODY`].
const MAX_NOTE: usize = 200;
/// Kolik feedbacku nejvys jde do prehledu (nove prvni, pak od nejnovejsiho).
const FEEDBACK_ROWS: usize = 500;
/// Herni server prepisuje radek stavu (`hd_server_status`) kazdych 10 s; starsi radek nez tolik
/// sekund znamena, ze server nebezi.
const STATUS_FRESH_S: i64 = 40;

/// Nastaveni z prikazove radky serveru: soubor `klic = hodnota`.
pub struct Config {
    db_host: String,
    db_port: u16,
    db_user: String,
    db_pass: String,
    db_auth: String,
    db_chars: String,
    smtp: Option<Smtp>,
    from: Mailbox,
    admins: Vec<Mailbox>,
    /// Adresa stranky do odkazu v e-mailech, bez lomitka na konci.
    site: Option<String>,
}

fn secret(map: &HashMap<String, String>, key: &str) -> Result<String> {
    if let Some(file) = map.get(&format!("{key}_soubor")) {
        let text = std::fs::read_to_string(file).with_context(|| format!("cteni {file}"))?;
        return Ok(text.trim().to_owned());
    }
    Ok(map.get(key).cloned().unwrap_or_default())
}

fn db_name(map: &HashMap<String, String>, key: &str, default: &str) -> Result<String> {
    let name = map.get(key).map_or(default, String::as_str);
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        bail!("{key}: jmeno databaze smi mit jen pismena, cislice a podtrzitko");
    }
    Ok(name.to_owned())
}

impl Config {
    pub fn load(file: &Path) -> Result<Self> {
        let text =
            std::fs::read_to_string(file).with_context(|| format!("cteni {}", file.display()))?;
        let mut map = HashMap::new();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                bail!("{}: radek bez '=': {line}", file.display());
            };
            map.insert(key.trim().to_owned(), value.trim().to_owned());
        }
        let get = |key: &str, default: &str| map.get(key).cloned().unwrap_or(default.to_owned());
        let smtp_server = get("smtp_server", "");
        let smtp = if smtp_server.is_empty() {
            None
        } else {
            Some(Smtp {
                server: smtp_server,
                port: get("smtp_port", "465").parse().context("smtp_port")?,
                user: get("smtp_uzivatel", ""),
                pass: secret(&map, "smtp_heslo")?,
            })
        };
        let mut admins = Vec::new();
        for address in get("spravci", "").split(',') {
            let address = address.trim();
            if !address.is_empty() {
                admins.push(
                    address
                        .parse()
                        .with_context(|| format!("spravci: {address}"))?,
                );
            }
        }
        let site = get("adresa_stranky", "");
        let site = site.trim_end_matches('/');
        if !site.is_empty() && !site.starts_with("https://") && !site.starts_with("http://") {
            bail!("adresa_stranky ma zacinat https://");
        }
        Ok(Self {
            db_host: get("db_adresa", "127.0.0.1"),
            db_port: get("db_port", "3306").parse().context("db_port")?,
            db_user: get("db_uzivatel", "acore"),
            db_pass: secret(&map, "db_heslo")?,
            db_auth: db_name(&map, "db_auth", "acore_auth")?,
            db_chars: db_name(&map, "db_characters", "acore_characters")?,
            smtp,
            from: get("posta_od", "Argent Stand <hd@localhost>")
                .parse()
                .context("posta_od")?,
            admins,
            site: (!site.is_empty()).then(|| site.to_owned()),
        })
    }
}

/// Limity zadosti; meni je spravce na strance spravy (tabulka `hd_web_nastaveni`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Limits {
    /// Registrace je otevrena.
    open: bool,
    /// Nejvys tolik zadosti ze vsech adres za `total_minutes`.
    total: u32,
    total_minutes: u32,
    /// Nejvys tolik zadosti z jedne adresy za `ip_minutes`.
    per_ip: u32,
    ip_minutes: u32,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            open: true,
            total: 10,
            total_minutes: 60,
            per_ip: 2,
            ip_minutes: 24 * 60,
        }
    }
}

const LIMIT_KEYS: [&str; 5] = [
    "registrace",
    "limit_celkem",
    "limit_celkem_minut",
    "limit_adresa",
    "limit_adresa_minut",
];

impl Limits {
    fn set(&mut self, key: &str, value: u32) {
        match key {
            "registrace" => self.open = value != 0,
            "limit_celkem" => self.total = value,
            "limit_celkem_minut" => self.total_minutes = value.max(1),
            "limit_adresa" => self.per_ip = value,
            "limit_adresa_minut" => self.ip_minutes = value.max(1),
            _ => {}
        }
    }

    fn json(&self) -> Value {
        j!({
            "registrace": self.open,
            "limit_celkem": self.total,
            "limit_celkem_minut": self.total_minutes,
            "limit_adresa": self.per_ip,
            "limit_adresa_minut": self.ip_minutes,
        })
    }
}

pub struct Ucty {
    pool: Pool,
    db_auth: String,
    db_chars: String,
    posta: Posta,
    admins: Vec<Mailbox>,
    site: Option<String>,
    auth: Arc<Auth>,
    rng: ring::rand::SystemRandom,
    attempts: Mutex<HashMap<IpAddr, VecDeque<Instant>>>,
}

// --- kontroly vstupu ----------------------------------------------------------------------------------

/// Jmeno uctu: 3 az 16 pismen a cislic, zacina pismenem.
fn valid_username(name: &str) -> bool {
    (3..=16).contains(&name.len())
        && name.bytes().all(|b| b.is_ascii_alphanumeric())
        && name.as_bytes()[0].is_ascii_alphabetic()
}

/// Heslo: 8 az 16 znaku ASCII bez mezer (delsi hra neprijme).
fn valid_password(pass: &str) -> bool {
    (8..=16).contains(&pass.len()) && pass.bytes().all(|b| b.is_ascii_graphic())
}

/// E-mail malymi pismeny, pokud vypada jako adresa (`nekdo@domena.neco`). Zamerne prisnejsi nez
/// norma: zadne uvozovky, zavorky ani ridici znaky, ktere by se dostaly do hlavicek zpravy.
fn normal_email(email: &str) -> Option<String> {
    let email = email.trim().to_ascii_lowercase();
    if email.len() > MAX_EMAIL {
        return None;
    }
    let (local, domain) = email.split_once('@')?;
    let local_ok = !local.is_empty()
        && local
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._%+-".contains(&b))
        && !local.starts_with('.')
        && !local.ends_with('.');
    let domain_ok = domain.contains('.')
        && domain.split('.').all(|part| {
            !part.is_empty()
                && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                && !part.starts_with('-')
                && !part.ends_with('-')
        });
    (local_ok && domain_ok).then_some(email)
}

/// Plati pravidlo pro adresu? Pravidlo je adresa nebo sit (`203.0.113.7`, `203.0.113.0/24`).
fn ip_rule_matches(rule: &str, ip: IpAddr) -> bool {
    allow::Net::parse(rule).is_ok_and(|net| net.contains(ip))
}

/// Plati pravidlo pro e-mail? Pravidlo je cela adresa, nebo domena (`@example.com`,
/// `example.com`), ktera plati i pro jeji poddomeny.
fn email_rule_matches(rule: &str, email: &str) -> bool {
    let rule = rule.trim().to_ascii_lowercase();
    let Some((_, domain)) = email.split_once('@') else {
        return false;
    };
    let wanted_domain = match rule.strip_prefix('@') {
        Some(domain) => Some(domain),
        None if !rule.contains('@') => Some(rule.as_str()),
        None => None,
    };
    match wanted_domain {
        Some("") => false,
        Some(wanted) => domain == wanted || domain.ends_with(&format!(".{wanted}")),
        None => rule == email,
    }
}

/// Pravidlo, jak se ulozi; `None`, kdyz nedava smysl.
fn normal_rule(kind: &str, pattern: &str) -> Option<String> {
    let pattern = pattern.trim().to_ascii_lowercase();
    match kind {
        "ip" => allow::Net::parse(&pattern).ok().map(|_| pattern),
        "email" => {
            let domain = pattern.strip_prefix('@').unwrap_or(&pattern);
            let as_address = normal_email(&pattern).is_some();
            let as_domain = normal_email(&format!("x@{domain}")).is_some();
            (as_address || as_domain).then_some(pattern)
        }
        _ => None,
    }
}

/// Stav, ktery smi spravce feedbacku nastavit.
fn valid_feedback_state(state: &str) -> bool {
    FEEDBACK_STATES.contains(&state)
}

/// Poznamka spravce k feedbacku: jeden radek (ridici znaky jsou mezery) bez mezer na okrajich,
/// nejvys [`MAX_NOTE`] znaku.
fn feedback_note(note: &str) -> String {
    let line: String = note
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    line.trim().chars().take(MAX_NOTE).collect()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Otisk klice z odkazu (SHA-256): v databazi je jen otisk, z jejiho obsahu odkaz neslozis.
fn token_hash(token_hex: &str) -> Option<Vec<u8>> {
    if token_hex.len() != 64 || !token_hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some(
        ring::digest::digest(
            &ring::digest::SHA256,
            token_hex.to_ascii_lowercase().as_bytes(),
        )
        .as_ref()
        .to_vec(),
    )
}

fn error(status: StatusCode, code: &str) -> Response {
    json(status, j!({ "error": code }))
}

fn server_error(what: &str, e: &anyhow::Error) -> Response {
    eprintln!("{} ucty: {what}: {e:#}", crate::stamp());
    error(StatusCode::INTERNAL_SERVER_ERROR, "server")
}

fn body_json(headers: &HeaderMap, body: &[u8]) -> Result<Value, Response> {
    if !is_json(headers) {
        return Err(error(StatusCode::UNSUPPORTED_MEDIA_TYPE, "format"));
    }
    serde_json::from_slice(body).map_err(|_| error(StatusCode::BAD_REQUEST, "format"))
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

/// Jak dopadlo rozhodnuti o zadosti.
enum Decided {
    Approved { user: String, email: String },
    Rejected,
    /// Zadost uz rozhodnuta byla; jak.
    Already(String),
    /// Jmeno nebo e-mail mezitim dostal jiny ucet.
    Taken(&'static str),
    Missing,
}

/// Zadost ke schvaleni: jmeno, e-mail, sul, overovac, stav.
type PendingRow = (String, String, Vec<u8>, Vec<u8>, String);

/// Proc zadost nejde prijmout: stav odpovedi a kod pro stranku.
type Refused = (StatusCode, &'static str);

impl Ucty {
    /// Pripoji se k databazi, zalozi tabulky a nahlasi auth, ze stranka ma nabizet registraci.
    pub async fn open(config: Config, auth: Arc<Auth>, state: Option<&Path>) -> Result<Arc<Self>> {
        let opts = OptsBuilder::default()
            .ip_or_hostname(config.db_host.clone())
            .tcp_port(config.db_port)
            .user(Some(config.db_user.clone()))
            .pass(Some(config.db_pass.clone()));
        let pool = Pool::new(opts);
        let posta = Posta::new(config.smtp, config.from, state.map(|dir| dir.join("posta")))?;
        let ucty = Arc::new(Self {
            pool,
            db_auth: config.db_auth,
            db_chars: config.db_chars,
            posta,
            admins: config.admins,
            site: config.site,
            auth: Arc::clone(&auth),
            rng: ring::rand::SystemRandom::new(),
            attempts: Mutex::default(),
        });
        ucty.create_tables()
            .await
            .context("databaze hry (tabulky hd_web_*)")?;
        auth.offer_registration();
        Ok(ucty)
    }

    /// Radek do uvodniho vypisu serveru.
    pub fn summary(&self) -> String {
        let posta = if self.posta.real() {
            format!(
                "e-maily na ucty spravcu a {} adres z nastaveni",
                self.admins.len()
            )
        } else {
            "posta NENI nastavena, zpravy se jen ukladaji do slozky posta".to_owned()
        };
        let link = if self.site.is_some() {
            ""
        } else {
            ", bez adresa_stranky e-maily nenesou odkaz"
        };
        format!("databaze {}, {posta}{link}", self.db_auth)
    }

    async fn conn(&self) -> Result<Conn> {
        let mut conn = self.pool.get_conn().await.context("spojeni s databazi")?;
        conn.query_drop(format!("USE `{}`", self.db_auth)).await?;
        Ok(conn)
    }

    async fn create_tables(&self) -> Result<()> {
        let mut conn = self.conn().await?;
        conn.query_drop(
            "CREATE TABLE IF NOT EXISTS `hd_web_zadost` (\
             `id` int unsigned NOT NULL AUTO_INCREMENT,\
             `username` varchar(16) NOT NULL,\
             `email` varchar(100) NOT NULL,\
             `salt` binary(32) NOT NULL,\
             `verifier` binary(32) NOT NULL,\
             `ip` varchar(45) NOT NULL,\
             `created` datetime NOT NULL,\
             `state` varchar(12) NOT NULL DEFAULT 'ceka',\
             `token` binary(32) NOT NULL,\
             `decided` datetime DEFAULT NULL,\
             `decided_by` varchar(64) NOT NULL DEFAULT '',\
             `account` int unsigned NOT NULL DEFAULT 0,\
             PRIMARY KEY (`id`), UNIQUE KEY `email` (`email`), KEY `created` (`created`)\
             ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4",
        )
        .await?;
        conn.query_drop(
            "CREATE TABLE IF NOT EXISTS `hd_web_filtr` (\
             `id` int unsigned NOT NULL AUTO_INCREMENT,\
             `druh` varchar(8) NOT NULL,\
             `vzor` varchar(100) NOT NULL,\
             `poznamka` varchar(100) NOT NULL DEFAULT '',\
             `created` datetime NOT NULL,\
             PRIMARY KEY (`id`), UNIQUE KEY `pravidlo` (`druh`, `vzor`)\
             ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4",
        )
        .await?;
        conn.query_drop(
            "CREATE TABLE IF NOT EXISTS `hd_web_nastaveni` (\
             `klic` varchar(32) NOT NULL,\
             `hodnota` int unsigned NOT NULL,\
             PRIMARY KEY (`klic`)\
             ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4",
        )
        .await?;
        Ok(())
    }

    async fn limits(&self, conn: &mut Conn) -> Result<Limits> {
        let rows: Vec<(String, u32)> = conn
            .query("SELECT `klic`, `hodnota` FROM `hd_web_nastaveni`")
            .await?;
        let mut limits = Limits::default();
        for (key, value) in rows {
            limits.set(&key, value);
        }
        Ok(limits)
    }

    /// Zapocita pokus z adresy; `Err` rika, za jak dlouho smi adresa zkusit dalsi.
    fn attempt(&self, ip: IpAddr, now: Instant) -> Result<(), Duration> {
        let mut map = self.attempts.lock().unwrap_or_else(PoisonError::into_inner);
        if map.len() >= MAX_TRACKED {
            map.retain(|_, times| {
                times
                    .back()
                    .is_some_and(|t| now.saturating_duration_since(*t) < ATTEMPT_WINDOW)
            });
        }
        let times = map.entry(ip).or_default();
        while times
            .front()
            .is_some_and(|t| now.saturating_duration_since(*t) >= ATTEMPT_WINDOW)
        {
            times.pop_front();
        }
        if times.len() >= ATTEMPTS {
            let oldest = times.front().copied().unwrap_or(now);
            return Err(ATTEMPT_WINDOW.saturating_sub(now.saturating_duration_since(oldest)));
        }
        times.push_back(now);
        Ok(())
    }

    /// Jmeno spravce, pokud dotaz nese sezeni uctu s pravy spravce hry.
    async fn admin(&self, headers: &HeaderMap) -> Result<String, Response> {
        let Some((_, user)) = self.auth.session_user(headers) else {
            return Err(error(StatusCode::UNAUTHORIZED, "prihlaseni"));
        };
        let level = async {
            let mut conn = self.conn().await?;
            let level: Option<u32> = conn
                .exec_first(
                    "SELECT IFNULL(MAX(x.`gmlevel`), 0) FROM `account` a \
                     LEFT JOIN `account_access` x ON x.`id` = a.`id` WHERE a.`username` = ?",
                    (&*user,),
                )
                .await?;
            anyhow::Ok(level.unwrap_or(0))
        }
        .await
        .map_err(|e| server_error("prava spravce", &e))?;
        if level < ADMIN_LEVEL {
            return Err(error(StatusCode::FORBIDDEN, "prava"));
        }
        Ok(user.to_string())
    }

    fn mail_admins(self: &Arc<Self>, subject: String, body: String) {
        let ucty = Arc::clone(self);
        tokio::spawn(async move {
            // Adresati: e-maily uctu s pravy spravce a adresy `spravci` z nastaveni, kazda jednou.
            let mut to = ucty.admins.clone();
            match ucty.admin_emails().await {
                Ok(emails) => {
                    for email in emails {
                        if let Ok(mailbox) = email.parse::<Mailbox>() {
                            if !to.iter().any(|known| known.email == mailbox.email) {
                                to.push(mailbox);
                            }
                        }
                    }
                }
                Err(e) => eprintln!("{} ucty: e-maily spravcu: {e:#}", crate::stamp()),
            }
            let to = if !to.is_empty() {
                to
            } else if ucty.posta.real() {
                eprintln!(
                    "{} ucty: zadny spravce nema e-mail, zprava o zadosti nema komu jit",
                    crate::stamp()
                );
                return;
            } else {
                // Bez spravcu a bez SMTP se zprava aspon ulozi (zkousky na tomto pocitaci).
                vec![placeholder_admin()]
            };
            if let Err(e) = ucty.posta.send(&to, &subject, &body).await {
                eprintln!("{} ucty: e-mail spravcum neodesel: {e:#}", crate::stamp());
            }
        });
    }

    /// E-maily uctu s pravy spravce hry.
    async fn admin_emails(&self) -> Result<Vec<String>> {
        let mut conn = self.conn().await?;
        Ok(conn
            .exec(
                "SELECT DISTINCT a.`email` FROM `account` a JOIN `account_access` x ON x.`id` = a.`id` \
                 WHERE x.`gmlevel` >= ? AND a.`email` <> ''",
                (ADMIN_LEVEL,),
            )
            .await?)
    }

    /// Ucet sezeni: cislo, e-mail a uroven prav.
    async fn own_account(&self, user: &str) -> Result<Option<(u32, String, u32)>> {
        let mut conn = self.conn().await?;
        Ok(conn
            .exec_first(
                "SELECT a.`id`, a.`email`, \
                 IFNULL((SELECT MAX(x.`gmlevel`) FROM `account_access` x WHERE x.`id` = a.`id`), 0) \
                 FROM `account` a WHERE a.`username` = ?",
                (user,),
            )
            .await?)
    }

    /// Zapise spravci e-mail, pokud ho nema jiny ucet ani cizi zadost.
    async fn set_admin_email(&self, id: u32, email: &str) -> Result<Option<Refused>> {
        let mut conn = self.conn().await?;
        let used: Option<u32> = conn
            .exec_first(
                "SELECT 1 FROM `account` WHERE (`email` = ? OR `reg_mail` = ?) AND `id` <> ? UNION \
                 SELECT 1 FROM `hd_web_zadost` WHERE `email` = ? AND `account` <> ? LIMIT 1",
                (email, email, id, email, id),
            )
            .await?;
        if used.is_some() {
            return Ok(Some((StatusCode::CONFLICT, "email_obsazen")));
        }
        conn.exec_drop(
            "UPDATE `account` SET `email` = ?, `reg_mail` = IF(`reg_mail` = '', ?, `reg_mail`) \
             WHERE `id` = ?",
            (email, email, id),
        )
        .await?;
        Ok(None)
    }

    /// Schvali zadost: zalozi herni ucet ze soli a overovace ulozenych u zadosti.
    async fn approve(self: &Arc<Self>, id: u32, by: &str) -> Result<Decided> {
        let mut conn = self.conn().await?;
        let mut tx = conn.start_transaction(TxOpts::default()).await?;
        let row: Option<PendingRow> = tx
            .exec_first(
                "SELECT `username`, `email`, `salt`, `verifier`, `state` FROM `hd_web_zadost` \
                 WHERE `id` = ? FOR UPDATE",
                (id,),
            )
            .await?;
        let Some((user, email, salt, verifier, state)) = row else {
            return Ok(Decided::Missing);
        };
        if state != "ceka" {
            return Ok(Decided::Already(state));
        }
        let name_taken: Option<u32> = tx
            .exec_first("SELECT `id` FROM `account` WHERE `username` = ?", (&user,))
            .await?;
        if name_taken.is_some() {
            return Ok(Decided::Taken("user"));
        }
        let email_taken: Option<u32> = tx
            .exec_first(
                "SELECT `id` FROM `account` WHERE `email` = ? OR `reg_mail` = ? LIMIT 1",
                (&email, &email),
            )
            .await?;
        if email_taken.is_some() {
            return Ok(Decided::Taken("email"));
        }
        tx.exec_drop(
            "INSERT INTO `account` (`username`, `salt`, `verifier`, `email`, `reg_mail`, `expansion`) \
             VALUES (?, ?, ?, ?, ?, 2)",
            (&user, salt, verifier, &email, &email),
        )
        .await?;
        let account = tx.last_insert_id().context("cislo noveho uctu")?;
        tx.exec_drop(
            "INSERT INTO `realmcharacters` (`realmid`, `acctid`, `numchars`) \
             SELECT `id`, ?, 0 FROM `realmlist`",
            (account,),
        )
        .await?;
        // Sul a overovac uz u zadosti nejsou potreba.
        tx.exec_drop(
            "UPDATE `hd_web_zadost` SET `state` = 'schvalena', `decided` = NOW(), `decided_by` = ?, \
             `account` = ?, `salt` = ?, `verifier` = ? WHERE `id` = ?",
            (by, account, vec![0u8; 32], vec![0u8; 32], id),
        )
        .await?;
        tx.commit().await?;
        eprintln!(
            "{} ucty: zadost {id} schvalena ({by}), vznikl ucet {user}",
            crate::stamp()
        );
        // Zadatel se dozvi, ze muze hrat.
        if let Ok(to) = email.parse::<Mailbox>() {
            let ucty = Arc::clone(self);
            let site = self.site.clone().unwrap_or_default();
            let name = user.clone();
            tokio::spawn(async move {
                let body = format!(
                    "Ahoj,\r\n\r\ntvoje žádost o účet {name} ve hře Argent Stand byla schválena. \
                     Přihlásíš se jménem a heslem, které jsi zadal při registraci.\r\n\r\n{site}\r\n"
                );
                if let Err(e) = ucty
                    .posta
                    .send(&[to], "Argent Stand: účet je schválený", &body)
                    .await
                {
                    eprintln!("{} ucty: e-mail zadateli neodesel: {e:#}", crate::stamp());
                }
            });
        }
        Ok(Decided::Approved { user, email })
    }

    async fn reject(&self, id: u32, by: &str) -> Result<Decided> {
        let mut conn = self.conn().await?;
        let state: Option<String> = conn
            .exec_first("SELECT `state` FROM `hd_web_zadost` WHERE `id` = ?", (id,))
            .await?;
        match state.as_deref() {
            None => Ok(Decided::Missing),
            Some("ceka") => {
                conn.exec_drop(
                    "UPDATE `hd_web_zadost` SET `state` = 'zamitnuta', `decided` = NOW(), \
                     `decided_by` = ?, `salt` = ?, `verifier` = ? WHERE `id` = ? AND `state` = 'ceka'",
                    (by, vec![0u8; 32], vec![0u8; 32], id),
                )
                .await?;
                eprintln!("{} ucty: zadost {id} zamitnuta ({by})", crate::stamp());
                Ok(Decided::Rejected)
            }
            Some(other) => Ok(Decided::Already(other.to_owned())),
        }
    }

    async fn decide(self: &Arc<Self>, id: u32, action: &str, by: &str) -> Response {
        let result = match action {
            "schvalit" => self.approve(id, by).await,
            "zamitnout" => self.reject(id, by).await,
            _ => return error(StatusCode::BAD_REQUEST, "format"),
        };
        match result {
            Ok(Decided::Approved { user, email }) => json(
                StatusCode::OK,
                j!({ "ok": true, "state": "schvalena", "user": user, "email": email }),
            ),
            Ok(Decided::Rejected) => json(StatusCode::OK, j!({ "ok": true, "state": "zamitnuta" })),
            Ok(Decided::Already(state)) => json(
                StatusCode::CONFLICT,
                j!({ "error": "rozhodnuto", "state": state }),
            ),
            Ok(Decided::Taken(what)) => json(
                StatusCode::CONFLICT,
                j!({ "error": "obsazeno", "what": what }),
            ),
            Ok(Decided::Missing) => error(StatusCode::NOT_FOUND, "neni"),
            Err(e) => server_error("rozhodnuti o zadosti", &e),
        }
    }

    /// Ulozi zadost, pokud ji limity, pravidla a jedinecnost jmena a e-mailu dovoli.
    async fn store_request(
        &self,
        user: &str,
        email: &str,
        ip: IpAddr,
        salt: [u8; 32],
        verifier: [u8; 32],
        token_stored: Vec<u8>,
    ) -> Result<Result<u64, Refused>> {
        let mut conn = self.conn().await?;
        let limits = self.limits(&mut conn).await?;
        if !limits.open {
            return Ok(Err((StatusCode::FORBIDDEN, "zavreno")));
        }
        let rules: Vec<(String, String)> = conn
            .query("SELECT `druh`, `vzor` FROM `hd_web_filtr`")
            .await?;
        let blocked = rules.iter().any(|(kind, pattern)| match kind.as_str() {
            "ip" => ip_rule_matches(pattern, ip),
            "email" => email_rule_matches(pattern, email),
            _ => false,
        });
        if blocked {
            eprintln!("{} ucty: zadost z {ip} odmitnuta pravidlem", crate::stamp());
            return Ok(Err((StatusCode::FORBIDDEN, "odmitnuto")));
        }
        let total: Option<u32> = conn
            .exec_first(
                "SELECT COUNT(*) FROM `hd_web_zadost` WHERE `created` > NOW() - INTERVAL ? MINUTE",
                (limits.total_minutes,),
            )
            .await?;
        let from_ip: Option<u32> = conn
            .exec_first(
                "SELECT COUNT(*) FROM `hd_web_zadost` WHERE `ip` = ? \
                 AND `created` > NOW() - INTERVAL ? MINUTE",
                (ip.to_string(), limits.ip_minutes),
            )
            .await?;
        if total.unwrap_or(0) >= limits.total || from_ip.unwrap_or(0) >= limits.per_ip {
            eprintln!("{} ucty: zadost z {ip} odmitnuta limitem", crate::stamp());
            return Ok(Err((StatusCode::TOO_MANY_REQUESTS, "limit")));
        }
        let email_used: Option<u32> = conn
            .exec_first(
                "SELECT 1 FROM `hd_web_zadost` WHERE `email` = ? UNION \
                 SELECT 1 FROM `account` WHERE `email` = ? OR `reg_mail` = ? LIMIT 1",
                (email, email, email),
            )
            .await?;
        if email_used.is_some() {
            return Ok(Err((StatusCode::CONFLICT, "email_obsazen")));
        }
        let name_used: Option<u32> = conn
            .exec_first(
                "SELECT 1 FROM `hd_web_zadost` WHERE `username` = ? AND `state` = 'ceka' UNION \
                 SELECT 1 FROM `account` WHERE `username` = ? LIMIT 1",
                (user, user),
            )
            .await?;
        if name_used.is_some() {
            return Ok(Err((StatusCode::CONFLICT, "jmeno_obsazeno")));
        }
        let inserted = conn
            .exec_drop(
                "INSERT INTO `hd_web_zadost` (`username`, `email`, `salt`, `verifier`, `ip`, \
                 `created`, `token`) VALUES (?, ?, ?, ?, ?, NOW(), ?)",
                (
                    user,
                    email,
                    salt.to_vec(),
                    verifier.to_vec(),
                    ip.to_string(),
                    token_stored,
                ),
            )
            .await;
        match inserted {
            Ok(()) => Ok(Ok(conn.last_insert_id().unwrap_or(0))),
            // Dve zadosti se stejnym e-mailem naraz: druhou zastavi jedinecny klic.
            Err(mysql_async::Error::Server(e)) if e.code == 1062 => {
                Ok(Err((StatusCode::CONFLICT, "email_obsazen")))
            }
            Err(e) => Err(e.into()),
        }
    }
}

/// Adresat ulozenych zprav, kdyz nastaveni zadne spravce nema.
fn placeholder_admin() -> Mailbox {
    Mailbox::new(
        None,
        lettre::Address::new("spravce", "localhost").expect("pevna adresa"),
    )
}

// --- `/api/registrace` -----------------------------------------------------------------------------

/// `POST /api/registrace` s `{"user","pass","email"}`: zalozi zadost o ucet.
async fn register(
    State(ucty): State<Arc<Ucty>>,
    ConnectInfo(ClientAddr(peer)): ConnectInfo<ClientAddr>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let value = match body_json(&headers, &body) {
        Ok(value) => value,
        Err(response) => return response,
    };
    let ip = allow::canonical(peer.ip());
    if let Err(wait) = ucty.attempt(ip, Instant::now()) {
        return locked(wait);
    }
    let user = text(&value, "user").trim().to_ascii_uppercase();
    let pass = text(&value, "pass");
    if !valid_username(&user) {
        return error(StatusCode::BAD_REQUEST, "jmeno");
    }
    if !valid_password(pass) {
        return error(StatusCode::BAD_REQUEST, "heslo");
    }
    let Some(email) = normal_email(text(&value, "email")) else {
        return error(StatusCode::BAD_REQUEST, "email");
    };
    let (Ok(srp_user), Ok(srp_pass)) = (NormalizedString::new(&user), NormalizedString::new(pass))
    else {
        return error(StatusCode::BAD_REQUEST, "format");
    };

    let mut token = [0u8; 32];
    if ucty.rng.fill(&mut token).is_err() {
        return error(StatusCode::INTERNAL_SERVER_ERROR, "server");
    }
    let token = hex(&token);
    let token_stored = token_hash(&token).unwrap_or_default();
    // Heslo konci tady: dal jde jen sul a overovac, ze kterych ho zpatky nikdo neprecte.
    let (salt, verifier) = benilla_srp::generate_account(&srp_user, &srp_pass);

    let id = match ucty
        .store_request(&user, &email, ip, salt, verifier, token_stored)
        .await
    {
        Ok(Ok(id)) => id,
        Ok(Err((status, code))) => return error(status, code),
        Err(e) => return server_error("ulozeni zadosti", &e),
    };

    eprintln!("{} ucty: zadost {id} o ucet {user} z {ip}", crate::stamp());
    let link = match &ucty.site {
        Some(site) => format!(
            "Schválit nebo zamítnout:\r\n{site}/zadost.html?t={token}\r\n\r\n\
             Všechny žádosti a účty:\r\n{site}/sprava.html\r\n"
        ),
        None => "Žádost schválíš na stránce správy (sprava.html na adrese hry).\r\n".to_owned(),
    };
    ucty.mail_admins(
        format!("Argent Stand: žádost o účet {user}"),
        format!(
            "Nová žádost o účet ve hře Argent Stand.\r\n\r\n\
             Jméno účtu: {user}\r\nE-mail: {email}\r\nAdresa: {ip}\r\n\r\n{link}"
        ),
    );
    json(StatusCode::OK, j!({ "ok": true }))
}

// --- `/api/zadost`: odkaz z e-mailu -----------------------------------------------------------------

fn query_token(query: Option<&str>) -> Option<&str> {
    query?.split('&').find_map(|pair| pair.strip_prefix("t="))
}

async fn request_by_token(ucty: &Ucty, token: &str) -> Result<Option<(u32, Value)>> {
    let Some(hash) = token_hash(token) else {
        return Ok(None);
    };
    let mut conn = ucty.conn().await?;
    let row: Option<(u32, String, String, String, String, String)> = conn
        .exec_first(
            "SELECT `id`, `username`, `email`, `ip`, DATE_FORMAT(`created`, '%e. %c. %Y %H:%i'), \
             `state` FROM `hd_web_zadost` WHERE `token` = ?",
            (hash,),
        )
        .await?;
    Ok(row.map(|(id, user, email, ip, created, state)| {
        (
            id,
            j!({ "user": user, "email": email, "ip": ip, "created": created, "state": state }),
        )
    }))
}

/// `GET /api/zadost?t=<klic>`: co je to za zadost. Nic nemeni.
async fn request_info(State(ucty): State<Arc<Ucty>>, RawQuery(query): RawQuery) -> Response {
    let Some(token) = query_token(query.as_deref()) else {
        return error(StatusCode::BAD_REQUEST, "format");
    };
    match request_by_token(&ucty, token).await {
        Ok(Some((_, info))) => json(StatusCode::OK, info),
        Ok(None) => error(StatusCode::NOT_FOUND, "neni"),
        Err(e) => server_error("cteni zadosti", &e),
    }
}

/// `POST /api/zadost` s `{"t","akce"}`: schvali nebo zamitne zadost z odkazu.
async fn request_decide(
    State(ucty): State<Arc<Ucty>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let value = match body_json(&headers, &body) {
        Ok(value) => value,
        Err(response) => return response,
    };
    let id = match request_by_token(&ucty, text(&value, "t")).await {
        Ok(Some((id, _))) => id,
        Ok(None) => return error(StatusCode::NOT_FOUND, "neni"),
        Err(e) => return server_error("cteni zadosti", &e),
    };
    ucty.decide(id, text(&value, "akce"), "odkaz z e-mailu")
        .await
}

// --- `/api/sprava` -----------------------------------------------------------------------------------

/// Vytizeni stroje, na kterem server stranky bezi (na hostingu tentyz jako herni server), z textu
/// `/proc/loadavg` a `/proc/meminfo`: prumerna zatez za minutu, pocet jader a pamet v MB.
fn parse_load(loadavg: &str, meminfo: &str, cpus: usize) -> Option<Value> {
    let load: f64 = loadavg.split_whitespace().next()?.parse().ok()?;
    let kb = |key: &str| -> Option<u64> {
        meminfo
            .lines()
            .find_map(|line| line.strip_prefix(key)?.strip_prefix(':'))?
            .split_whitespace()
            .next()?
            .parse()
            .ok()
    };
    let total = kb("MemTotal")?;
    let available = kb("MemAvailable")?;
    Some(j!({
        "zatez": load, "jader": cpus,
        "pamet_mb": total / 1024, "pamet_vyuzito_mb": total.saturating_sub(available) / 1024,
    }))
}

/// [`parse_load`] tohoto stroje; `null` tam, kde `/proc` neni (Windows).
fn machine_load() -> Value {
    let read = |path: &str| std::fs::read_to_string(path).ok();
    let cpus = std::thread::available_parallelism().map_or(1, |n| n.get());
    read("/proc/loadavg")
        .zip(read("/proc/meminfo"))
        .and_then(|(load, mem)| parse_load(&load, &mem, cpus))
        .unwrap_or(Value::Null)
}

type RequestRow = (u32, String, String, String, String, String, String, String);
type AccountRow = (
    u32,
    String,
    String,
    String,
    String,
    String,
    u32,
    u32,
    u32,
    u32,
    String,
);
/// Ucet, her, prumerna uroven hrdiny x10, prumer vln x10, nejvic vln, sekund ve hre, vyher.
type GameRow = (u32, u32, i64, i64, u32, u64, u32);

impl Ucty {
    async fn game_stats(&self, conn: &mut Conn) -> Result<Vec<GameRow>> {
        let chars = &self.db_chars;
        // `account` a `hero_level` zapisuje hra od changelogu 53; starsi hry se k uctu priradi
        // pres hrdinu a uroven u nich neni.
        let query = |account: &str, level: &str| {
            format!(
                "SELECT {account} AS acc, COUNT(*), \
                 CAST(ROUND(IFNULL(AVG({level}), 0) * 10) AS SIGNED), \
                 CAST(ROUND(AVG(g.`waves`) * 10) AS SIGNED), MAX(g.`waves`), \
                 CAST(SUM(TIMESTAMPDIFF(SECOND, g.`started_at`, g.`ended_at`)) AS UNSIGNED), \
                 CAST(SUM(g.`result` = 'vyhra') AS UNSIGNED) \
                 FROM `{chars}`.`hd_game_player` p \
                 JOIN `{chars}`.`hd_game` g ON g.`id` = p.`game_id` \
                 LEFT JOIN `{chars}`.`characters` c ON c.`guid` = p.`player_guid` \
                 GROUP BY acc HAVING acc > 0"
            )
        };
        let new = query(
            "IF(p.`account` > 0, p.`account`, IFNULL(c.`account`, 0))",
            "NULLIF(p.`hero_level`, 0)",
        );
        match conn.query(new).await {
            Ok(rows) => Ok(rows),
            // Databaze hry jeste nema nove sloupce (server hry neni aktualizovany).
            Err(mysql_async::Error::Server(e)) if e.code == 1054 => {
                Ok(conn.query(query("IFNULL(c.`account`, 0)", "NULL")).await?)
            }
            Err(e) => Err(e.into()),
        }
    }

    async fn overview(&self) -> Result<Value> {
        let mut conn = self.conn().await?;
        let requests: Vec<RequestRow> = conn
            .query(
                "SELECT `id`, `username`, `email`, `ip`, DATE_FORMAT(`created`, '%Y-%m-%d %H:%i'), \
                 `state`, IFNULL(DATE_FORMAT(`decided`, '%Y-%m-%d %H:%i'), ''), `decided_by` \
                 FROM `hd_web_zadost` ORDER BY `state` = 'ceka' DESC, `id` DESC",
            )
            .await?;
        let accounts: Vec<AccountRow> = conn
            .query(
                "SELECT a.`id`, a.`username`, a.`email`, DATE_FORMAT(a.`joindate`, '%Y-%m-%d %H:%i'), \
                 a.`last_ip`, IFNULL(DATE_FORMAT(a.`last_login`, '%Y-%m-%d %H:%i'), ''), a.`online`, \
                 a.`totaltime`, \
                 IFNULL((SELECT MAX(x.`gmlevel`) FROM `account_access` x WHERE x.`id` = a.`id`), 0), \
                 EXISTS(SELECT 1 FROM `account_banned` b WHERE b.`id` = a.`id` AND b.`active` = 1 \
                 AND (b.`unbandate` > UNIX_TIMESTAMP() OR b.`unbandate` = b.`bandate`)), \
                 IFNULL((SELECT z.`ip` FROM `hd_web_zadost` z WHERE z.`account` = a.`id` LIMIT 1), '') \
                 FROM `account` a ORDER BY a.`id`",
            )
            .await?;
        let rules: Vec<(u32, String, String, String, String)> = conn
            .query(
                "SELECT `id`, `druh`, `vzor`, `poznamka`, DATE_FORMAT(`created`, '%Y-%m-%d %H:%i') \
                 FROM `hd_web_filtr` ORDER BY `druh`, `vzor`",
            )
            .await?;
        let limits = self.limits(&mut conn).await?;
        let feedback = self.feedback(&mut conn).await?;
        let server = self.server_status(&mut conn).await?;
        let games: HashMap<u32, GameRow> = self
            .game_stats(&mut conn)
            .await?
            .into_iter()
            .map(|row| (row.0, row))
            .collect();

        let requests: Vec<Value> = requests
            .into_iter()
            .map(|(id, user, email, ip, created, state, decided, by)| {
                j!({ "id": id, "user": user, "email": email, "ip": ip, "created": created,
                     "state": state, "decided": decided, "by": by })
            })
            .collect();
        let accounts: Vec<Value> = accounts
            .into_iter()
            .map(
                |(id, user, email, joined, last_ip, last_login, online, total, gm, banned, reg_ip)| {
                    let game = games.get(&id);
                    j!({
                        "id": id, "user": user, "email": email, "joined": joined,
                        "last_ip": last_ip, "last_login": last_login, "online": online != 0,
                        "server_s": total, "gm": gm, "banned": banned != 0, "reg_ip": reg_ip,
                        "games": game.map_or(0, |g| g.1),
                        "level": game.map_or(0.0, |g| g.2 as f64 / 10.0),
                        "waves": game.map_or(0.0, |g| g.3 as f64 / 10.0),
                        "waves_max": game.map_or(0, |g| g.4),
                        "game_s": game.map_or(0, |g| g.5),
                        "wins": game.map_or(0, |g| g.6),
                    })
                },
            )
            .collect();
        let rules: Vec<Value> = rules
            .into_iter()
            .map(|(id, kind, pattern, note, created)| {
                j!({ "id": id, "druh": kind, "vzor": pattern, "poznamka": note, "created": created })
            })
            .collect();
        Ok(j!({
            "zadosti": requests,
            "ucty": accounts,
            "filtry": rules,
            "nastaveni": limits.json(),
            "posta": self.posta.real(),
            "feedback": feedback,
            "server": server,
            "stroj": machine_load(),
        }))
    }

    /// Stav herniho serveru z radku, ktery si herni server sam prepisuje v databazi postav
    /// (`hd_server_status`, hd_status.cpp). `None`, kdyz tabulka jeste neni nebo je prazdna
    /// (herni server neni aktualizovany). Cisla z neaktualniho radku nic nerikaji: `online` je
    /// pak `false` a stranka je neukazuje.
    async fn server_status(&self, conn: &mut Conn) -> Result<Option<Value>> {
        let chars = &self.db_chars;
        let query = format!(
            "SELECT CAST(TIMESTAMPDIFF(SECOND, `updated`, NOW()) AS SIGNED), `uptime`, `sessions`, \
             `players`, `lobbies`, `games`, DATE_FORMAT(`updated`, '%Y-%m-%d %H:%i') \
             FROM `{chars}`.`hd_server_status` WHERE `id` = 1"
        );
        let row: Option<(i64, u32, u32, u32, u32, u32, String)> = match conn.query_first(query).await {
            Ok(row) => row,
            Err(mysql_async::Error::Server(e)) if e.code == 1146 => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        Ok(row.map(|(age, uptime, sessions, players, lobbies, games, updated)| {
            j!({
                "online": (0..=STATUS_FRESH_S).contains(&age), "updated": updated,
                "uptime_s": uptime, "sessions": sessions, "players": players,
                "lobbies": lobbies, "games": games,
            })
        }))
    }

    /// Feedback hracu z tabulky `hd_feedback` databaze postav: nove prvni, pak od nejnovejsiho.
    /// `None`, kdyz tabulka jeste neni (herni server neni aktualizovany).
    async fn feedback(&self, conn: &mut Conn) -> Result<Option<Vec<Value>>> {
        let chars = &self.db_chars;
        let query = format!(
            "SELECT `id`, DATE_FORMAT(`created`, '%Y-%m-%d %H:%i'), `account_name`, `hero`, \
             `hero_class`, `hero_level`, `kind`, `place`, `wave`, `client`, `text`, `state`, \
             `note`, IFNULL(DATE_FORMAT(`decided`, '%Y-%m-%d %H:%i'), ''), `decided_by` \
             FROM `{chars}`.`hd_feedback` ORDER BY `state` = 'novy' DESC, `id` DESC \
             LIMIT {FEEDBACK_ROWS}"
        );
        // Radek ma vic sloupcu, nez kolik umi n-tice: cte se po sloupcich.
        let rows: Vec<mysql_async::Row> = match conn.query(query).await {
            Ok(rows) => rows,
            Err(mysql_async::Error::Server(e)) if e.code == 1146 => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        let text = |row: &mut mysql_async::Row, column: usize| -> String {
            row.take(column).unwrap_or_default()
        };
        let number = |row: &mut mysql_async::Row, column: usize| -> u32 {
            row.take(column).unwrap_or_default()
        };
        Ok(Some(
            rows.into_iter()
                .map(|mut row| {
                    j!({
                        "id": number(&mut row, 0), "created": text(&mut row, 1),
                        "user": text(&mut row, 2), "hero": text(&mut row, 3),
                        "class": number(&mut row, 4), "level": number(&mut row, 5),
                        "kind": text(&mut row, 6), "place": text(&mut row, 7),
                        "wave": number(&mut row, 8), "client": text(&mut row, 9),
                        "text": text(&mut row, 10), "state": text(&mut row, 11),
                        "note": text(&mut row, 12), "decided": text(&mut row, 13),
                        "by": text(&mut row, 14),
                    })
                })
                .collect(),
        ))
    }

    /// Zapise stav a poznamku spravce k feedbacku, nebo feedback smaze.
    async fn change_feedback(&self, value: &Value, admin: &str) -> Result<Option<Refused>> {
        let Some(id) = value.get("id").and_then(Value::as_u64) else {
            return Ok(Some((StatusCode::BAD_REQUEST, "format")));
        };
        let delete = text(value, "akce") == "smazat";
        let state = text(value, "stav");
        if !delete && !valid_feedback_state(state) {
            return Ok(Some((StatusCode::BAD_REQUEST, "format")));
        }
        let chars = &self.db_chars;
        let mut conn = self.conn().await?;
        let found: Option<u32> = conn
            .exec_first(
                format!("SELECT 1 FROM `{chars}`.`hd_feedback` WHERE `id` = ?"),
                (id,),
            )
            .await?;
        if found.is_none() {
            return Ok(Some((StatusCode::NOT_FOUND, "feedback_neni")));
        }
        if delete {
            conn.exec_drop(
                format!("DELETE FROM `{chars}`.`hd_feedback` WHERE `id` = ?"),
                (id,),
            )
            .await?;
            return Ok(None);
        }
        conn.exec_drop(
            format!(
                "UPDATE `{chars}`.`hd_feedback` SET `state` = ?, `note` = ?, `decided` = NOW(), \
                 `decided_by` = ? WHERE `id` = ?"
            ),
            (state, feedback_note(text(value, "poznamka")), admin, id),
        )
        .await?;
        Ok(None)
    }

    async fn set_ban(&self, id: u32, action: &str, admin: &str, reason: &str) -> Result<Option<Refused>> {
        let mut conn = self.conn().await?;
        match action {
            "zablokovat" => {
                let level: Option<u32> = conn
                    .exec_first(
                        "SELECT IFNULL(MAX(`gmlevel`), 0) FROM `account_access` WHERE `id` = ?",
                        (id,),
                    )
                    .await?;
                if level.unwrap_or(0) >= ADMIN_LEVEL {
                    // Spravce se ze stranky zablokovat neda, at se nikdo nezamkne venku.
                    return Ok(Some((StatusCode::FORBIDDEN, "spravce")));
                }
                conn.exec_drop(
                    "UPDATE `account_banned` SET `active` = 0 WHERE `id` = ?",
                    (id,),
                )
                .await?;
                conn.exec_drop(
                    "INSERT INTO `account_banned` (`id`, `bandate`, `unbandate`, `bannedby`, \
                     `banreason`, `active`) SELECT `id`, UNIX_TIMESTAMP(), UNIX_TIMESTAMP(), ?, ?, 1 \
                     FROM `account` WHERE `id` = ? \
                     ON DUPLICATE KEY UPDATE `active` = 1, `unbandate` = `bandate`",
                    (admin, reason, id),
                )
                .await?;
            }
            "odblokovat" => {
                conn.exec_drop(
                    "UPDATE `account_banned` SET `active` = 0 WHERE `id` = ?",
                    (id,),
                )
                .await?;
            }
            _ => return Ok(Some((StatusCode::BAD_REQUEST, "format"))),
        }
        Ok(None)
    }

    async fn change_rule(&self, value: &Value) -> Result<Option<Refused>> {
        let mut conn = self.conn().await?;
        match text(value, "akce") {
            "pridat" => {
                let kind = text(value, "druh");
                let Some(pattern) = normal_rule(kind, text(value, "vzor")) else {
                    return Ok(Some((StatusCode::BAD_REQUEST, "vzor")));
                };
                let note: String = text(value, "poznamka").chars().take(100).collect();
                conn.exec_drop(
                    "INSERT INTO `hd_web_filtr` (`druh`, `vzor`, `poznamka`, `created`) \
                     VALUES (?, ?, ?, NOW()) ON DUPLICATE KEY UPDATE `poznamka` = VALUES(`poznamka`)",
                    (kind, pattern, note),
                )
                .await?;
            }
            "smazat" => {
                let Some(id) = value.get("id").and_then(Value::as_u64) else {
                    return Ok(Some((StatusCode::BAD_REQUEST, "format")));
                };
                conn.exec_drop("DELETE FROM `hd_web_filtr` WHERE `id` = ?", (id,))
                    .await?;
            }
            _ => return Ok(Some((StatusCode::BAD_REQUEST, "format"))),
        }
        Ok(None)
    }

    async fn change_limits(&self, value: &Value) -> Result<()> {
        let mut conn = self.conn().await?;
        for key in LIMIT_KEYS {
            let number = match value.get(key) {
                Some(Value::Bool(on)) => u64::from(*on),
                Some(other) => match other.as_u64() {
                    Some(number) => number,
                    None => continue,
                },
                None => continue,
            };
            let number = number.min(1_000_000) as u32;
            conn.exec_drop(
                "INSERT INTO `hd_web_nastaveni` (`klic`, `hodnota`) VALUES (?, ?) \
                 ON DUPLICATE KEY UPDATE `hodnota` = VALUES(`hodnota`)",
                (key, number),
            )
            .await?;
        }
        Ok(())
    }

    async fn delete_request(&self, id: u32) -> Result<()> {
        let mut conn = self.conn().await?;
        conn.exec_drop("DELETE FROM `hd_web_zadost` WHERE `id` = ?", (id,))
            .await?;
        Ok(())
    }
}

/// Spolecny zacatek dotazu spravy se zmenou: kdo se pta a co posila.
async fn admin_post(
    ucty: &Ucty,
    headers: &HeaderMap,
    body: &[u8],
) -> Result<(String, Value), Response> {
    let admin = ucty.admin(headers).await?;
    let value = body_json(headers, body)?;
    Ok((admin, value))
}

fn done(what: &str, admin: &str, result: Result<Option<Refused>>) -> Response {
    match result {
        Ok(None) => {
            eprintln!("{} ucty: {what} ({admin})", crate::stamp());
            json(StatusCode::OK, j!({ "ok": true }))
        }
        Ok(Some((status, code))) => error(status, code),
        Err(e) => server_error(what, &e),
    }
}

/// `GET /api/sprava/prehled`: zadosti, ucty se statistikami, pravidla a limity.
async fn admin_overview(State(ucty): State<Arc<Ucty>>, headers: HeaderMap) -> Response {
    let admin = match ucty.admin(&headers).await {
        Ok(admin) => admin,
        Err(response) => return response,
    };
    match ucty.overview().await {
        Ok(mut value) => {
            value["spravce"] = Value::from(admin);
            json(StatusCode::OK, value)
        }
        Err(e) => server_error("prehled", &e),
    }
}

/// `POST /api/sprava/zadost` s `{"id","akce"}`: `schvalit`, `zamitnout`, `smazat`.
async fn admin_request(
    State(ucty): State<Arc<Ucty>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let (admin, value) = match admin_post(&ucty, &headers, &body).await {
        Ok(pair) => pair,
        Err(response) => return response,
    };
    let Some(id) = value.get("id").and_then(Value::as_u64) else {
        return error(StatusCode::BAD_REQUEST, "format");
    };
    let id = id as u32;
    if text(&value, "akce") != "smazat" {
        return ucty.decide(id, text(&value, "akce"), &admin).await;
    }
    let result = ucty.delete_request(id).await.map(|()| None);
    done(&format!("zadost {id} smazana"), &admin, result)
}

/// `POST /api/sprava/ucet` s `{"id","akce"}`: `zablokovat` (s `duvod`) nebo `odblokovat`.
async fn admin_account(
    State(ucty): State<Arc<Ucty>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let (admin, value) = match admin_post(&ucty, &headers, &body).await {
        Ok(pair) => pair,
        Err(response) => return response,
    };
    let Some(id) = value.get("id").and_then(Value::as_u64) else {
        return error(StatusCode::BAD_REQUEST, "format");
    };
    let id = id as u32;
    let action = text(&value, "akce");
    let reason: String = text(&value, "duvod").chars().take(200).collect();
    let result = ucty.set_ban(id, action, &admin, &reason).await;
    done(&format!("ucet {id}: {action}"), &admin, result)
}

/// `POST /api/sprava/filtr`: `{"akce":"pridat","druh","vzor","poznamka"}` nebo
/// `{"akce":"smazat","id"}`.
async fn admin_rule(State(ucty): State<Arc<Ucty>>, headers: HeaderMap, body: Bytes) -> Response {
    let (admin, value) = match admin_post(&ucty, &headers, &body).await {
        Ok(pair) => pair,
        Err(response) => return response,
    };
    let result = ucty.change_rule(&value).await;
    done("zmena pravidel", &admin, result)
}

/// `POST /api/sprava/nastaveni` s klici z [`LIMIT_KEYS`] (cisla; `registrace` i `true`/`false`).
async fn admin_limits(State(ucty): State<Arc<Ucty>>, headers: HeaderMap, body: Bytes) -> Response {
    let (admin, value) = match admin_post(&ucty, &headers, &body).await {
        Ok(pair) => pair,
        Err(response) => return response,
    };
    let result = ucty.change_limits(&value).await.map(|()| None);
    done("zmena limitu", &admin, result)
}

/// `POST /api/sprava/feedback`: `{"id","stav","poznamka"}` zapise stav (jeden z
/// [`FEEDBACK_STATES`]) a poznamku spravce, `{"id","akce":"smazat"}` feedback smaze.
async fn admin_feedback(
    State(ucty): State<Arc<Ucty>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let (admin, value) = match admin_post(&ucty, &headers, &body).await {
        Ok(pair) => pair,
        Err(response) => return response,
    };
    let id = value.get("id").and_then(Value::as_u64).unwrap_or(0);
    let what = if text(&value, "akce") == "smazat" {
        format!("feedback {id} smazan")
    } else {
        format!("feedback {id}: {}", text(&value, "stav"))
    };
    let result = ucty.change_feedback(&value, &admin).await;
    done(&what, &admin, result)
}

/// `GET /api/ucet`: ucet sezeni. `email_chybi` rika strance, ze spravce musi zadat e-mail.
async fn account_info(State(ucty): State<Arc<Ucty>>, headers: HeaderMap) -> Response {
    let Some((_, user)) = ucty.auth.session_user(&headers) else {
        return error(StatusCode::UNAUTHORIZED, "prihlaseni");
    };
    match ucty.own_account(&user).await {
        Ok(Some((_, email, level))) => {
            let admin = level >= ADMIN_LEVEL;
            json(
                StatusCode::OK,
                j!({ "user": &*user, "spravce": admin, "email": email,
                     "email_chybi": admin && email.is_empty() }),
            )
        }
        Ok(None) => error(StatusCode::NOT_FOUND, "neni"),
        Err(e) => server_error("cteni uctu", &e),
    }
}

/// `POST /api/ucet/email` s `{"email"}`: spravce si zapise (nebo zmeni) e-mail sveho uctu.
async fn account_email(
    State(ucty): State<Arc<Ucty>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let Some((_, user)) = ucty.auth.session_user(&headers) else {
        return error(StatusCode::UNAUTHORIZED, "prihlaseni");
    };
    let value = match body_json(&headers, &body) {
        Ok(value) => value,
        Err(response) => return response,
    };
    let Some(email) = normal_email(text(&value, "email")) else {
        return error(StatusCode::BAD_REQUEST, "email");
    };
    let id = match ucty.own_account(&user).await {
        Ok(Some((id, _, level))) if level >= ADMIN_LEVEL => id,
        Ok(Some(_)) => return error(StatusCode::FORBIDDEN, "prava"),
        Ok(None) => return error(StatusCode::NOT_FOUND, "neni"),
        Err(e) => return server_error("cteni uctu", &e),
    };
    let result = ucty.set_admin_email(id, &email).await;
    done("e-mail spravce zapsan", &user, result)
}

pub fn router(ucty: Arc<Ucty>) -> Router {
    Router::new()
        .route("/api/ucet", get(account_info))
        .route("/api/ucet/email", post(account_email))
        .route("/api/registrace", post(register))
        .route("/api/zadost", get(request_info).post(request_decide))
        .route("/api/sprava/prehled", get(admin_overview))
        .route("/api/sprava/zadost", post(admin_request))
        .route("/api/sprava/ucet", post(admin_account))
        .route("/api/sprava/filtr", post(admin_rule))
        .route("/api/sprava/nastaveni", post(admin_limits))
        .route("/api/sprava/feedback", post(admin_feedback))
        .layer(DefaultBodyLimit::max(MAX_BODY))
        .with_state(ucty)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_machine_load_reads_the_minute_average_and_used_memory() {
        let mem = "MemTotal:        8130000 kB\nMemFree:          200000 kB\nMemAvailable:    6082000 kB\n";
        let load = parse_load("0.68 0.66 0.77 1/321 50154\n", mem, 2).unwrap();
        assert_eq!(load["zatez"], 0.68);
        assert_eq!(load["jader"], 2);
        assert_eq!(load["pamet_mb"], 7939);
        assert_eq!(load["pamet_vyuzito_mb"], 2000);
        assert!(parse_load("", mem, 2).is_none());
        assert!(parse_load("0.5 0.5 0.5", "MemTotal: 5 kB\n", 2).is_none());
    }

    #[test]
    fn usernames_and_passwords_are_what_the_game_accepts() {
        assert!(valid_username("Pepa1"));
        assert!(!valid_username("ab"));
        assert!(!valid_username("1pepa"));
        assert!(!valid_username("pepa novak"));
        assert!(!valid_username("sedmnactznakuuuuu"));
        assert!(valid_password("tajne123"));
        assert!(!valid_password("kratke"));
        assert!(!valid_password("s mezerou 1"));
        assert!(!valid_password("sedmnactznakuuuuu"));
    }

    #[test]
    fn emails_are_normalized_and_odd_ones_refused() {
        assert_eq!(
            normal_email(" Pepa.Novak@Example.COM "),
            Some("pepa.novak@example.com".to_owned())
        );
        for bad in [
            "pepa",
            "pepa@localhost",
            "@example.com",
            "pepa@@example.com",
            "pepa@exam ple.com",
            "pepa@example.com\r\nBcc: x@y.z",
            "\"pepa\"@example.com",
            "pepa@-example.com",
        ] {
            assert_eq!(normal_email(bad), None, "{bad}");
        }
    }

    #[test]
    fn rules_match_addresses_networks_and_domains() {
        let ip = |text: &str| text.parse::<IpAddr>().unwrap();
        assert!(ip_rule_matches("203.0.113.7", ip("203.0.113.7")));
        assert!(!ip_rule_matches("203.0.113.7", ip("203.0.113.8")));
        assert!(ip_rule_matches("203.0.113.0/24", ip("203.0.113.8")));
        assert!(!ip_rule_matches("nesmysl", ip("203.0.113.8")));

        assert!(email_rule_matches("pepa@example.com", "pepa@example.com"));
        assert!(!email_rule_matches("pepa@example.com", "jana@example.com"));
        assert!(email_rule_matches("@example.com", "jana@example.com"));
        assert!(email_rule_matches("example.com", "jana@mail.example.com"));
        assert!(!email_rule_matches("example.com", "jana@notexample.com"));

        assert_eq!(
            normal_rule("ip", " 203.0.113.0/24 "),
            Some("203.0.113.0/24".into())
        );
        assert_eq!(normal_rule("ip", "example.com"), None);
        assert_eq!(
            normal_rule("email", "@Example.com"),
            Some("@example.com".into())
        );
        assert_eq!(normal_rule("email", "nic"), None);
        assert_eq!(normal_rule("jine", "x"), None);
    }

    #[test]
    fn the_link_key_is_stored_only_as_a_digest() {
        let token = "ab".repeat(32);
        let hash = token_hash(&token).unwrap();
        assert_eq!(hash.len(), 32);
        assert_eq!(token_hash(&token.to_ascii_uppercase()), Some(hash));
        assert_eq!(token_hash("abc"), None);
        assert_eq!(token_hash(&"zz".repeat(32)), None);
        assert_eq!(query_token(Some("x=1&t=abc")), Some("abc"));
        assert_eq!(query_token(None), None);
    }

    #[test]
    fn feedback_takes_only_known_states_and_a_short_clean_note() {
        for state in FEEDBACK_STATES {
            assert!(valid_feedback_state(state), "{state}");
        }
        for bad in ["", "Novy", "smazat", "novy "] {
            assert!(!valid_feedback_state(bad), "{bad}");
        }
        assert_eq!(feedback_note("  backlog 82\r\n"), "backlog 82");
        assert_eq!(feedback_note("dva\nradky"), "dva radky");
        let long = "ř".repeat(MAX_NOTE + 50);
        let note = feedback_note(&long);
        assert_eq!(note.chars().count(), MAX_NOTE);
        // Nejdelsi poznamka i s obalem JSON se vejde do nejvetsiho tela dotazu.
        let body = j!({ "id": 4_000_000_000_u32, "stav": "zamitnuto", "poznamka": note });
        assert!(body.to_string().len() <= MAX_BODY);
    }

    #[test]
    fn limits_follow_the_settings_table() {
        let mut limits = Limits::default();
        assert!(limits.open);
        limits.set("registrace", 0);
        limits.set("limit_celkem", 3);
        limits.set("limit_adresa_minut", 0);
        limits.set("neznamy", 9);
        assert!(!limits.open);
        assert_eq!(limits.total, 3);
        assert_eq!(limits.ip_minutes, 1);
    }
}
