//! Odesilani e-mailu: zpravy spravcum o novych zadostech o ucet a zadateli o schvaleni.
//!
//! S `smtp_server` v nastaveni jde posta pres SMTP s TLS (port 465 sifrovane hned, jiny port se
//! STARTTLS). Bez nej se zpravy jen ukladaji do slozky `posta` ve stavu serveru: tak se zkousi na
//! tomto pocitaci a tak se o zadost neprijde, kdyz posta jeste neni nastavena.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use anyhow::{Context, Result};
use lettre::message::header::ContentType;
use lettre::message::Mailbox;
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

/// Jak se dostat k postovnimu serveru.
pub struct Smtp {
    pub server: String,
    pub port: u16,
    pub user: String,
    pub pass: String,
}

pub struct Posta {
    transport: Option<AsyncSmtpTransport<Tokio1Executor>>,
    from: Mailbox,
    /// Slozka, kam se zpravy ukladaji, kdyz SMTP neni.
    folder: Option<PathBuf>,
    saved: AtomicU32,
}

impl Posta {
    pub fn new(smtp: Option<Smtp>, from: Mailbox, folder: Option<PathBuf>) -> Result<Self> {
        let transport = match smtp {
            None => None,
            Some(smtp) => {
                let builder = if smtp.port == 465 {
                    AsyncSmtpTransport::<Tokio1Executor>::relay(&smtp.server)
                } else {
                    AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&smtp.server)
                }
                .with_context(|| format!("postovni server {}", smtp.server))?
                .port(smtp.port);
                let builder = if smtp.user.is_empty() {
                    builder
                } else {
                    builder.credentials(Credentials::new(smtp.user, smtp.pass))
                };
                Some(builder.build())
            }
        };
        Ok(Self {
            transport,
            from,
            folder,
            saved: AtomicU32::new(0),
        })
    }

    /// Jde posta opravdu ven (SMTP), nebo se jen uklada?
    pub fn real(&self) -> bool {
        self.transport.is_some()
    }

    /// Posle zpravu kazdemu z `to` zvlast, at adresati nevidi jeden druheho.
    pub async fn send(&self, to: &[Mailbox], subject: &str, body: &str) -> Result<()> {
        for recipient in to {
            let message = Message::builder()
                .from(self.from.clone())
                .to(recipient.clone())
                .subject(subject)
                .header(ContentType::TEXT_PLAIN)
                .body(body.to_owned())
                .context("sestaveni zpravy")?;
            match (&self.transport, &self.folder) {
                (Some(transport), _) => {
                    transport.send(message).await.context("odeslani zpravy")?;
                }
                (None, Some(folder)) => {
                    tokio::fs::create_dir_all(folder).await.ok();
                    let n = self.saved.fetch_add(1, Ordering::Relaxed);
                    let stamp = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map_or(0, |d| d.as_secs());
                    let file = folder.join(format!("{stamp}_{n}.eml"));
                    tokio::fs::write(&file, message.formatted())
                        .await
                        .with_context(|| format!("zapis {}", file.display()))?;
                }
                (None, None) => {}
            }
        }
        Ok(())
    }
}
