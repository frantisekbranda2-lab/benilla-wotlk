//! `benilla-web-host`: server stranky pro klienta v prohlizeci. Dela to, co staticky hosting
//! neumi: vydava stranku s wasm (`--www`), herni soubory z retezce MPQ (`/data`), volne soubory
//! Hero Defense z disku (`/hd`) a preposila dva porty TCP (prihlaseni 3724, hra 8085) pres
//! WebSocket, protoze stranka si obycejny socket otevrit nemuze.
//!
//! `/data` vydava soubory hry (data Blizzardu), proto server bezi jen ve dvou podobach:
//!
//! - **Zkousky na tomto pocitaci** (bez prepinacu): posloucha jen na 127.0.0.1, bez prihlaseni.
//!   Jinou adresu odmitne.
//! - **Pro kamarady** (`--auth --tls`): smi poslouchat v siti. Vsechno krome prihlasovaci stranky
//!   chce sezeni zalozene prihlasenim hernim uctem ([`auth`]), provoz jde pres HTTPS s vlastnim
//!   certifikatem ([`tls`]) a spojeni se prijimaji jen z domacich siti a z VPN ([`allow`]).
//!   Verejny server to neni a byt nesmi.
//!
//! Vzor: wenilla (`crates/wenilla-host`), upraveno pro 3.3.5a a Hero Defense.

mod allow;
mod auth;
mod data;
mod listen;
mod loose;
mod posta;
mod static_site;
mod tls;
mod ucty;
mod ws;
mod zasoba;

use std::net::{IpAddr, SocketAddr, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{bail, Context, Result};
use axum::http::{HeaderName, HeaderValue};
use benilla_formats::Chain;
use clap::Parser;
use tower_http::set_header::SetResponseHeaderLayer;

/// Jedine dva porty, ktere proxy `/ws/{port}` vytoci: prihlasovaci a herni server.
const ALLOWED_PORTS: [u16; 2] = [3724, 8085];
/// Port prihlasovaciho serveru, u ktereho se overuje jmeno a heslo z formulare.
const AUTH_PORT: u16 = 3724;

#[derive(Parser)]
#[command(
    about = "Server stranky pro klienta Argent Stand v prohlizeci. Bez prepinacu jen pro zkousky \
             na tomto pocitaci; pro kamarady s --auth --tls."
)]
struct Cli {
    /// Adresa, na ktere server posloucha. Jina nez tento pocitac (127.0.0.1) jde jen s
    /// `--auth --tls`.
    #[arg(long, default_value = "127.0.0.1:8090")]
    bind: String,
    /// Slozka se sestavenou strankou (`web/dist`).
    #[arg(long)]
    www: PathBuf,
    /// Slozka `Data` instalace 3.3.5a (plne nebo zmensene), stejna, jakou cte klient na Windows.
    #[arg(long)]
    data: PathBuf,
    /// Pocitac s prihlasovacim a hernim serverem, kam miri proxy `/ws/{port}`.
    #[arg(long, default_value = "127.0.0.1")]
    upstream: String,
    /// Slozka `assets` modulu Hero Defense (modely, obrazky); na strance `/hd/assets`.
    #[arg(long)]
    hd_assets: Option<PathBuf>,
    /// Slozka `glue` modulu Hero Defense (menu); na strance `/hd/glue`.
    #[arg(long)]
    hd_glue: Option<PathBuf>,
    /// Slozka s addony (`Interface/AddOns`); na strance `/hd/Interface/AddOns`.
    #[arg(long)]
    addons: Option<PathBuf>,
    /// Prihlaseni hernim uctem: bez nej server nevyda nic nez prihlasovaci stranku.
    #[arg(long)]
    auth: bool,
    /// HTTPS (WebGPU mimo localhost bez HTTPS nebezi). Bez `--tls-cert` si server vystavi vlastni
    /// certifikat do slozky `--state` a prohlizec pred nim poprve varuje.
    #[arg(long)]
    tls: bool,
    /// Certifikat, kteremu prohlizece veri (PEM i s mezilehlymi certifikaty, napr. `fullchain.pem`
    /// od Let's Encrypt), misto vlastniho. Patri k nemu `--tls-key`.
    #[arg(long, requires = "tls_key")]
    tls_cert: Option<PathBuf>,
    /// Soukromy klic k `--tls-cert` (PEM, napr. `privkey.pem`). Nesmi byt v gitu.
    #[arg(long, requires = "tls_cert")]
    tls_key: Option<PathBuf>,
    /// Slozka, kam si server uklada certifikat se soukromym klicem (`--tls`) a seznam souboru,
    /// ktere se naucil davat klientum do zasoby. Nesmi byt v gitu.
    #[arg(long)]
    state: Option<PathBuf>,
    /// Dalsi jmeno nebo adresa do vlastniho certifikatu (lze opakovat). Adresy tohoto pocitace v
    /// domaci siti a ve VPN se pridaji samy.
    #[arg(long = "tls-name")]
    tls_names: Vec<String>,
    /// Vystavi novy vlastni certifikat, i kdyz ulozeny jeste plati. Kamaradi pak musi znovu potvrdit
    /// varovani prohlizece (nebo znovu nainstalovat certifikat).
    #[arg(long)]
    tls_new: bool,
    /// Sit nebo adresa, ze ktere smi prijit klient (lze opakovat), napr. `26.0.0.0/8` nebo
    /// `192.168.1.0/24`. Vychozi: domaci site a Radmin VPN. Verejny rozsah server odmitne.
    #[arg(long)]
    allow: Vec<String>,
    /// Pusti klienty odkudkoli z internetu, bez seznamu adres. Jen s `--auth` a `--tls`: data hry
    /// pak chrani jen prihlaseni hernim uctem a brzda hadani hesel.
    #[arg(long, conflicts_with = "allow")]
    public: bool,
    /// Soubor s nastavenim zadosti o ucet a spravy uctu (databaze hry, posta, spravci; vzor je
    /// `ucty.vzor` u skriptu hostingu). S nim stranka nabizi registraci a spravu uctu
    /// (`sprava.html`). Jen s `--auth`. Nesmi byt v gitu.
    #[arg(long, requires = "auth")]
    ucty: Option<PathBuf>,
    /// Jmeno, pod kterym stranka smi odpovidat (lze opakovat), napr. domena a jeji `www`. Dotaz na
    /// jine jmeno (stara domena, hola adresa serveru) server odmitne; tento pocitac (`127.0.0.1`,
    /// `localhost`) projde vzdy. Bez prepinace odpovida na kazde jmeno.
    #[arg(long = "host")]
    hosts: Vec<String>,
}

/// Jmeno z dotazu (hlavicka `Host`, u HTTP/2 adresa dotazu) bez portu, malymi pismeny.
fn asked_host(req: &axum::extract::Request) -> Option<String> {
    let raw = req
        .headers()
        .get(axum::http::header::HOST)
        .and_then(|v| v.to_str().ok())
        .or_else(|| req.uri().authority().map(|a| a.as_str()))?;
    let name = match raw.strip_prefix('[') {
        // `[::1]:443`
        Some(v6) => v6.split(']').next().unwrap_or(v6),
        None => raw.rsplit_once(':').map_or(raw, |(name, port)| {
            if port.bytes().all(|b| b.is_ascii_digit()) {
                name
            } else {
                raw
            }
        }),
    };
    Some(name.trim_end_matches('.').to_ascii_lowercase())
}

/// Smi stranka odpovedet pod jmenem `host`? Prazdny seznam povoluje vse.
fn host_allowed(hosts: &[String], host: Option<&str>) -> bool {
    if hosts.is_empty() {
        return true;
    }
    match host {
        Some("127.0.0.1" | "localhost" | "::1") => true,
        Some(h) => hosts.iter().any(|allowed| allowed == h),
        None => false,
    }
}

/// Pojistka `--host`: dotaz na jine jmeno konci 421 jeste pred branou a strankou.
async fn only_hosts(
    axum::extract::State(hosts): axum::extract::State<Arc<Vec<String>>>,
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    use axum::response::IntoResponse;
    if host_allowed(&hosts, asked_host(&req).as_deref()) {
        next.run(req).await
    } else {
        (
            axum::http::StatusCode::MISDIRECTED_REQUEST,
            "Tato adresa uz neplati.\n",
        )
            .into_response()
    }
}

/// Cas pro vypis na konzoli (`4.12. 14:05:09`; mistni, a kdyz ho system neda, svetovy).
pub(crate) fn stamp() -> String {
    let now = time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc());
    format!(
        "{}.{}. {:02}:{:02}:{:02}",
        now.day(),
        u8::from(now.month()),
        now.hour(),
        now.minute(),
        now.second()
    )
}

/// Adresy tohoto pocitace v domacich sitich a ve VPN: na nich server uvidi kamaradi. Jmeno
/// pocitace se na Windows preklada na adresy vsech jeho sitovych karet.
fn local_addresses() -> Vec<IpAddr> {
    let Some(name) = std::env::var("COMPUTERNAME")
        .ok()
        .or_else(|| std::env::var("HOSTNAME").ok())
    else {
        return Vec::new();
    };
    let Ok(resolved) = (name.as_str(), 0).to_socket_addrs() else {
        return Vec::new();
    };
    let mut list = Vec::new();
    for addr in resolved {
        let ip = allow::canonical(addr.ip());
        let link_local = match ip {
            IpAddr::V4(v4) => v4.is_link_local(),
            IpAddr::V6(v6) => v6.segments()[0] & 0xffc0 == 0xfe80,
        };
        if !ip.is_loopback() && !link_local && allow::is_private(ip) && !list.contains(&ip) {
            list.push(ip);
        }
    }
    list
}

/// Jmena a adresy do certifikatu: tento pocitac, adresa z `--bind`, adresy v sitich a `--tls-name`.
fn certificate_names(bind: IpAddr, locals: &[IpAddr], extra: &[String]) -> Vec<String> {
    let mut names = vec![
        "localhost".to_owned(),
        "127.0.0.1".to_owned(),
        "::1".to_owned(),
    ];
    let bind = (!bind.is_unspecified()).then(|| bind.to_string());
    let candidates = bind
        .into_iter()
        .chain(locals.iter().map(IpAddr::to_string))
        .chain(extra.iter().map(|n| n.trim().to_owned()));
    for name in candidates {
        if !name.is_empty() && !names.iter().any(|n| n.eq_ignore_ascii_case(&name)) {
            names.push(name);
        }
    }
    names
}

fn url(scheme: &str, ip: IpAddr, port: u16) -> String {
    match ip {
        IpAddr::V4(ip) => format!("{scheme}://{ip}:{port}/"),
        IpAddr::V6(ip) => format!("{scheme}://[{ip}]:{port}/"),
    }
}

/// Adresy, ktere se daji poslat kamaradum: podle toho, kde server posloucha.
fn friend_urls(local: SocketAddr, locals: &[IpAddr]) -> Vec<String> {
    let label = |ip: IpAddr| match ip {
        IpAddr::V4(v4) if v4.octets()[0] == 26 => "  (Radmin VPN)",
        IpAddr::V4(_) => "  (domaci sit)",
        IpAddr::V6(_) => "",
    };
    let shown: Vec<IpAddr> = if local.ip().is_unspecified() {
        locals
            .iter()
            .copied()
            .filter(|ip| ip.is_ipv4() == local.is_ipv4())
            .collect()
    } else if local.ip().is_loopback() {
        Vec::new()
    } else {
        vec![local.ip()]
    };
    shown
        .into_iter()
        .map(|ip| format!("{}{}", url("https", ip, local.port()), label(ip)))
        .collect()
}

/// Radek o klientovi do uvodniho vypisu: jak je velky a kolik z nej pujde po siti. Druha hodnota
/// rika, ze nektera zabalena kopie je starsi nez klient, tedy z jineho sestaveni: server by ji
/// prohlizeci vydal misto noveho klienta.
fn client_summary(www: &Path) -> Option<(String, bool)> {
    const WASM: &str = "benilla_web_bg.wasm";
    let whole = std::fs::metadata(www.join(WASM)).ok()?;
    let mb = |bytes: u64| (bytes + (1 << 19)) >> 20;
    let mut packed = Vec::new();
    let mut stale = false;
    for (ext, name) in [("br", "brotli"), ("gz", "gzip")] {
        let Ok(copy) = std::fs::metadata(www.join(format!("{WASM}.{ext}"))) else {
            continue;
        };
        packed.push(format!("{} MB ({name})", mb(copy.len())));
        // `gzip` i `brotli` davaji kopii cas souboru, ze ktereho vznikla, jen ho zaokrouhli.
        if let (Ok(copy), Ok(whole)) = (copy.modified(), whole.modified()) {
            stale |= copy + std::time::Duration::from_secs(2) < whole;
        }
    }
    let over_the_wire = if packed.is_empty() {
        "po siti jde cely (zabalene kopie dela web/build.sh)".to_owned()
    } else {
        format!("po siti zabaleny na {}", packed.join(" nebo "))
    };
    Some((format!("{} MB, {over_the_wire}", mb(whole.len())), stale))
}

fn fixed_header(name: &'static str, value: &'static str) -> SetResponseHeaderLayer<HeaderValue> {
    SetResponseHeaderLayer::if_not_present(
        HeaderName::from_static(name),
        HeaderValue::from_static(value),
    )
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    // Kontroly prepinacu jeste pred otevrenim dat a portu: odmitnuty server nema nic otevrit.
    let bind_addrs: Vec<SocketAddr> = tokio::net::lookup_host(&cli.bind)
        .await
        .with_context(|| format!("adresa {} (ceka se adresa:port)", cli.bind))?
        .collect();
    let Some(first_bind) = bind_addrs.first().copied() else {
        bail!("adresa {} se neprelozila na zadnou adresu", cli.bind);
    };
    let friends = cli.auth && cli.tls;
    if !friends && bind_addrs.iter().any(|a| !a.ip().is_loopback()) {
        bail!(
            "{} neni adresa tohoto pocitace. Server vydava data hry: mimo 127.0.0.1 smi \
             poslouchat jen s prihlasenim a HTTPS (--auth --tls).",
            cli.bind
        );
    }
    let own_cert_options = !cli.tls_names.is_empty() || cli.tls_new;
    if !cli.tls && (own_cert_options || cli.tls_cert.is_some()) {
        bail!("--tls-cert, --tls-key, --tls-name a --tls-new patri k --tls");
    }
    if cli.tls_cert.is_some() && own_cert_options {
        bail!(
            "--tls-name a --tls-new se tykaji certifikatu, ktery si server vystavuje sam; s \
             --tls-cert se nepouzivaji"
        );
    }
    if cli.public && !friends {
        bail!("--public jde jen s prihlasenim a HTTPS (--auth --tls)");
    }
    let allow = Arc::new(if cli.public {
        allow::Allow::everyone()
    } else {
        allow::Allow::from_args(&cli.allow).map_err(anyhow::Error::msg)?
    });

    let chain = Arc::new(
        Chain::open(&cli.data).with_context(|| format!("otevreni {}", cli.data.display()))?,
    );
    eprintln!(
        "data: {} (jazyk {})",
        cli.data.display(),
        chain.locale().folder
    );

    let data = data::Data::new(chain);
    let mut roots = Vec::new();
    for (prefix, dir) in [
        ("assets", &cli.hd_assets),
        ("glue", &cli.hd_glue),
        ("Interface/AddOns", &cli.addons),
    ] {
        if let Some(dir) = dir {
            if !dir.is_dir() {
                bail!("{} neni slozka", dir.display());
            }
            eprintln!("/hd/{prefix}: {}", dir.display());
            roots.push((prefix, dir.clone()));
        }
    }

    let locals = local_addresses();
    let identity = match (cli.tls, &cli.tls_cert, &cli.tls_key) {
        (false, ..) => None,
        (true, Some(cert), Some(key)) => Some(tls::provided(cert, key)?),
        (true, ..) => {
            let dir = cli.state.as_deref().context(
                "--tls potrebuje --state <slozka>, kam se ulozi certifikat a klic (nebo \
                 --tls-cert a --tls-key s certifikatem odjinud)",
            )?;
            let names = certificate_names(first_bind.ip(), &locals, &cli.tls_names);
            Some(tls::identity(dir, &names, cli.tls_new)?)
        }
    };

    let auth = auth::Auth::new(
        cli.auth,
        cli.tls,
        auth::srp_verifier(&cli.upstream, AUTH_PORT),
    );
    let ucty = match &cli.ucty {
        Some(file) => {
            let config = ucty::Config::load(file)?;
            Some(ucty::Ucty::open(config, Arc::clone(&auth), cli.state.as_deref()).await?)
        }
        None => None,
    };
    let roots: loose::Roots = Arc::new(roots);
    let zasoba = Arc::new(zasoba::Zasoba::new(
        Arc::clone(&data),
        Arc::clone(&roots),
        &cli.www,
        cli.state.as_deref(),
    ));
    let hosts: Arc<Vec<String>> = Arc::new(
        cli.hosts
            .iter()
            .map(|h| h.trim().trim_end_matches('.').to_ascii_lowercase())
            .filter(|h| !h.is_empty())
            .collect(),
    );
    if !hosts.is_empty() {
        eprintln!("  jmena stranky: jen {} (--host)", hosts.join(", "));
    }
    let app = data::router(Arc::clone(&data))
        .merge(loose::router(roots))
        // Jen nad soubory: co si klient vyzada zvlast, to mu v zasobe chybelo.
        .layer(axum::middleware::from_fn_with_state(
            Arc::clone(&zasoba),
            zasoba::learn,
        ))
        .merge(zasoba::router(Arc::clone(&zasoba)))
        .merge(ws::router(
            cli.upstream.clone(),
            ALLOWED_PORTS,
            Arc::clone(&auth),
        ))
        .merge(auth::router(Arc::clone(&auth)))
        .merge(
            ucty.as_ref()
                .map_or_else(axum::Router::new, |ucty| ucty::router(Arc::clone(ucty))),
        )
        .merge(static_site::router(&cli.www))
        // Brana je pred vsim vcetne stranky: kontrola puvodu dotazu a (s `--auth`) sezeni.
        .layer(axum::middleware::from_fn_with_state(auth, auth::gate))
        .layer(axum::middleware::from_fn_with_state(hosts, only_hosts))
        .layer(fixed_header("x-content-type-options", "nosniff"))
        .layer(fixed_header("referrer-policy", "no-referrer"))
        .layer(fixed_header("x-frame-options", "DENY"));

    let listener = tokio::net::TcpListener::bind(&bind_addrs[..])
        .await
        .with_context(|| format!("nelze poslouchat na {}", cli.bind))?;
    let local = listener.local_addr().context("adresa serveru")?;
    if !friends && !local.ip().is_loopback() {
        bail!("{local} neni adresa tohoto pocitace; mimo 127.0.0.1 jen s --auth --tls");
    }

    let scheme = if cli.tls { "https" } else { "http" };
    let here = match local.ip() {
        ip if ip.is_unspecified() && local.is_ipv4() => IpAddr::from([127, 0, 0, 1]),
        ip if ip.is_unspecified() => IpAddr::from(std::net::Ipv6Addr::LOCALHOST),
        ip => ip,
    };
    eprintln!("benilla-web-host: {}", url(scheme, here, local.port()));
    eprintln!("  stranka: {}", cli.www.display());
    match client_summary(&cli.www) {
        Some((summary, stale)) => {
            eprintln!("  klient: {summary}");
            if stale {
                eprintln!(
                    "  POZOR: zabalena kopie klienta je starsi nez klient, prohlizec by dostal \
                     stare sestaveni. Pust web/build.sh znovu."
                );
            }
        }
        None => eprintln!("  klient: CHYBI, ve slozce stranky neni benilla_web_bg.wasm"),
    }
    eprintln!("  zasoba: {}", zasoba.manifest_summary());
    eprintln!("  herni server: {}", cli.upstream);
    eprintln!(
        "  prihlaseni: {}",
        if cli.auth {
            "hernim uctem (bez prihlaseni server nevyda nic nez prihlasovaci stranku)"
        } else {
            "ZADNE, jen pro zkousky na tomto pocitaci"
        }
    );
    match &ucty {
        Some(ucty) => eprintln!("  zadosti o ucet a sprava uctu: {}", ucty.summary()),
        None => eprintln!("  zadosti o ucet a sprava uctu: vypnute (--ucty)"),
    }
    if cli.public {
        eprintln!("  povolene site: VSECHNY (--public), data chrani jen prihlaseni hernim uctem");
    } else if friends {
        eprintln!("  povolene site: {allow}");
    }
    if let Some(identity) = &identity {
        eprintln!("  certifikat: {}", identity.cert_file.display());
        eprintln!("  otisk SHA-256: {}", identity.fingerprint);
        if !identity.own {
            eprintln!(
                "  Certifikat je dodany (--tls-cert): prohlizec mu veri, kdyz je vystaveny na \
                 jmeno, pod kterym kamaradi server otviraji. Po jeho obnoveni pust server znovu."
            );
        }
        if identity.fresh {
            eprintln!(
                "  Certifikat je novy: prohlizec kamarada stranku poprve oznaci za nezabezpecenou. \
                 V Chromu se pokracuje tlacitkem Rozsirena nastaveni a odkazem Pokracovat na web. \
                 Otisk vyse ma souhlasit s otiskem, ktery prohlizec ukaze u certifikatu."
            );
        }
        if !identity.missing.is_empty() {
            eprintln!(
                "  Pozor: ulozeny certifikat nezna {}. Varovani prohlizece pujde potvrdit i tak; \
                 novy certifikat vystavi --tls-new.",
                identity.missing.join(", ")
            );
        }
    }
    if friends {
        let urls = friend_urls(local, &locals);
        if identity.as_ref().is_some_and(|identity| !identity.own) {
            eprintln!(
                "  adresa pro kamarady: https://<jmeno z certifikatu>:{}/ (na adrese s cislem by \
                 prohlizec certifikat neuznal)",
                local.port()
            );
        } else if urls.is_empty() {
            eprintln!("  Server posloucha jen na tomto pocitaci; kamaradi se na nej nedostanou.");
        } else {
            eprintln!("  adresy pro kamarady:");
            for line in urls {
                eprintln!("    {line}");
            }
        }
    }

    // Seznam jmen ze vsech archivu se sklada vteriny; at je hotovy, nez prijde prvni klient.
    tokio::task::spawn_blocking(move || data.index_json().map(drop));

    let acceptor = identity
        .as_ref()
        .map(|identity| tokio_rustls::TlsAcceptor::from(Arc::clone(&identity.config)));
    let guarded = listen::Guarded::spawn(listener, acceptor, allow).context("naslouchani")?;
    axum::serve(
        guarded,
        app.into_make_service_with_connect_info::<listen::ClientAddr>(),
    )
    .await
    .context("beh serveru")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_host_list_lets_only_its_names_and_this_computer_through() {
        let hosts = vec!["hra.example".to_string(), "www.hra.example".to_string()];
        let ask = |host: &str| {
            let req = axum::extract::Request::builder()
                .uri("/")
                .header("host", host)
                .body(axum::body::Body::empty())
                .unwrap();
            host_allowed(&hosts, asked_host(&req).as_deref())
        };
        assert!(ask("hra.example") && ask("WWW.Hra.Example:443") && ask("hra.example."));
        assert!(ask("127.0.0.1:8443") && ask("localhost") && ask("[::1]:443"));
        assert!(!ask("stara.example") && !ask("203.0.113.7") && !ask("hra.example.evil.test"));
        // Bez seznamu odpovida na kazde jmeno; dotaz bez jmena seznamem neprojde.
        assert!(host_allowed(&[], Some("cokoli.example")) && host_allowed(&[], None));
        assert!(!host_allowed(&hosts, None));
    }

    fn ip(text: &str) -> IpAddr {
        text.parse().unwrap()
    }

    #[test]
    fn the_client_line_tells_what_goes_over_the_wire() {
        let dir = std::env::temp_dir().join(format!(
            "benilla-web-host-test-summary-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(client_summary(&dir), None);

        let wasm = dir.join("benilla_web_bg.wasm");
        std::fs::write(&wasm, vec![0u8; 3 << 20]).unwrap();
        let (line, stale) = client_summary(&dir).unwrap();
        assert!(line.starts_with("3 MB, po siti jde cely"), "{line}");
        assert!(!stale);

        // Kopie s casem klienta je v poradku, i kdyz ho zabaleni zaokrouhlilo dolu.
        let made = std::fs::metadata(&wasm).unwrap().modified().unwrap();
        let copy = dir.join("benilla_web_bg.wasm.br");
        std::fs::write(&copy, vec![0u8; 1 << 19]).unwrap();
        let file = std::fs::File::options().write(true).open(&copy).unwrap();
        file.set_modified(made - std::time::Duration::from_secs(1))
            .unwrap();
        let (line, stale) = client_summary(&dir).unwrap();
        assert_eq!(line, "3 MB, po siti zabaleny na 1 MB (brotli)");
        assert!(!stale);

        // Starsi kopie je z jineho sestaveni.
        file.set_modified(made - std::time::Duration::from_secs(60))
            .unwrap();
        let (_, stale) = client_summary(&dir).unwrap();
        assert!(stale);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn certificate_names_cover_this_computer_and_its_networks_once() {
        let locals = [ip("26.1.2.3"), ip("192.168.1.20")];
        let names = certificate_names(
            ip("0.0.0.0"),
            &locals,
            &["hd.example".into(), " 192.168.1.20 ".into(), String::new()],
        );
        assert_eq!(
            names,
            [
                "localhost",
                "127.0.0.1",
                "::1",
                "26.1.2.3",
                "192.168.1.20",
                "hd.example"
            ]
        );
        let bound = certificate_names(ip("192.168.1.20"), &[], &[]);
        assert_eq!(bound, ["localhost", "127.0.0.1", "::1", "192.168.1.20"]);
        let local_only = certificate_names(ip("127.0.0.1"), &[], &[]);
        assert_eq!(local_only, ["localhost", "127.0.0.1", "::1"]);
    }

    #[test]
    fn friend_urls_follow_where_the_server_listens() {
        let locals = [ip("26.1.2.3"), ip("192.168.1.20"), ip("fd12::1")];
        assert_eq!(
            friend_urls("0.0.0.0:8443".parse().unwrap(), &locals),
            [
                "https://26.1.2.3:8443/  (Radmin VPN)",
                "https://192.168.1.20:8443/  (domaci sit)"
            ]
        );
        assert_eq!(
            friend_urls("26.1.2.3:8443".parse().unwrap(), &locals),
            ["https://26.1.2.3:8443/  (Radmin VPN)"]
        );
        assert_eq!(
            friend_urls("[::]:8443".parse().unwrap(), &locals),
            ["https://[fd12::1]:8443/"]
        );
        assert!(friend_urls("127.0.0.1:8443".parse().unwrap(), &locals).is_empty());
    }
}
