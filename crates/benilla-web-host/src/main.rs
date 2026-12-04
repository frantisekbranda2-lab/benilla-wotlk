//! `benilla-web-host`: mistni server pro klienta v prohlizeci. Dela to, co staticky hosting
//! neumi: vydava stranku s wasm (`--www`), herni soubory z retezce MPQ (`/data`), volne soubory
//! Hero Defense z disku (`/hd`) a preposila dva porty TCP (prihlaseni 3724, hra 8085) pres
//! WebSocket, protoze stranka si obycejny socket otevrit nemuze.
//!
//! **Jen pro zkousky na tomto pocitaci.** `/data` vydava soubory hry (data Blizzardu) komukoli,
//! kdo se k adrese dostane, bez prihlaseni. Server proto posloucha jen na 127.0.0.1 a jinou adresu
//! odmitne. Server pro kamarady musi byt za prihlasenim (faze 3).
//!
//! Vzor: wenilla (`crates/wenilla-host`), upraveno pro 3.3.5a a Hero Defense.

mod data;
mod loose;
mod static_site;
mod ws;

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{bail, Context, Result};
use benilla_formats::Chain;
use clap::Parser;

/// Jedine dva porty, ktere proxy `/ws/{port}` vytoci: prihlasovaci a herni server.
const ALLOWED_PORTS: [u16; 2] = [3724, 8085];

#[derive(Parser)]
#[command(about = "Mistni server pro klienta Hero Defense v prohlizeci (jen pro zkousky na tomto pocitaci)")]
struct Cli {
    /// Adresa, na ktere server posloucha. Jen tento pocitac: jina nez 127.0.0.1 se odmitne.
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
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    let chain = Arc::new(
        Chain::open(&cli.data).with_context(|| format!("otevreni {}", cli.data.display()))?,
    );
    eprintln!("data: {} (jazyk {})", cli.data.display(), chain.locale().folder);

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

    let app = data::router(chain)
        .merge(loose::router(roots))
        .merge(ws::router(cli.upstream.clone(), ALLOWED_PORTS))
        .merge(static_site::router(&cli.www));

    let listener = tokio::net::TcpListener::bind(&cli.bind)
        .await
        .with_context(|| format!("nelze poslouchat na {}", cli.bind))?;
    let local = listener.local_addr().context("adresa serveru")?;
    if !local.ip().is_loopback() {
        bail!(
            "{} neni adresa tohoto pocitace. Tento server vydava data hry bez prihlaseni, \
             smi poslouchat jen na 127.0.0.1.",
            cli.bind
        );
    }
    eprintln!(
        "benilla-web-host: http://{local}/ (stranka {}, servery na {})",
        cli.www.display(),
        cli.upstream
    );
    axum::serve(listener, app).await.context("beh serveru")
}
