//! HTTPS (`--tls`). WebGPU bezi mimo `localhost` jen v zabezpecenem kontextu, takze stranka pro
//! kamarady musi jit pres HTTPS, a pres ne jde i heslo z formulare.
//!
//! Certifikat jde dodat ([`provided`], `--tls-cert` a `--tls-key`): takovy, kteremu prohlizece
//! veri samy, treba od Let's Encrypt pro jmeno serveru na hostingu. Bez nej si server certifikat
//! vystavi sam pri prvnim spusteni ([`identity`]) a ulozi ho do slozky `--state`:
//!
//! - `hd-web.crt`: certifikat (DER). Tenhle soubor smi ven: kdo si ho nainstaluje mezi duveryhodne
//!   korenove certifikaty, tomu prohlizec prestane ukazovat varovani.
//! - `hd-web.key`: soukromy klic (PKCS#8 DER). **Nikomu nedavat, nedavat do gitu.**
//! - `hd-web.txt`: do kdy certifikat plati a pro ktera jmena a adresy je vystaveny.
//!
//! Certifikat podepisuje sam sebe a neni certifikacni autorita (`CA:FALSE`, jen overeni serveru):
//! i kdyby klic unikl, nejde jim podepsat certifikat pro jinou stranku. Dalsi spusteni pouzije
//! ulozeny certifikat, dokud plati, aby kamaradum zustala jejich vyjimka nebo instalace.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{anyhow, bail, Context, Result};
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};

const CERT_FILE: &str = "hd-web.crt";
const KEY_FILE: &str = "hd-web.key";
const INFO_FILE: &str = "hd-web.txt";
/// Platnost noveho certifikatu.
const VALID_DAYS: i64 = 730;
/// Tolik dni pred koncem platnosti se vystavi novy.
const RENEW_DAYS: u64 = 14;

/// Certifikat a klic pripravene pro server.
pub struct Identity {
    pub config: Arc<rustls::ServerConfig>,
    /// Otisk SHA-256 certifikatu, jak ho ukazuje prohlizec.
    pub fingerprint: String,
    /// Soubor s certifikatem (ten, ktery smi ke kamaradum).
    pub cert_file: PathBuf,
    /// Certifikat si vystavil server sam: prohlizec pred nim varuje, dokud ho kamarad nepotvrdi
    /// nebo nenainstaluje. `false` je certifikat dodany zvenku.
    pub own: bool,
    /// Certifikat se prave vystavil: prvni spusteni, konec platnosti, nebo `--tls-new`.
    pub fresh: bool,
    /// Jmena a adresy, ktere server ted ma, ale ulozeny certifikat je nezna.
    pub missing: Vec<String>,
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// `hd-web.txt`: prvni radek `plati-do=<unix>`, dalsi radky jmena.
fn parse_info(text: &str) -> Option<(u64, Vec<String>)> {
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    let until = lines.next()?.strip_prefix("plati-do=")?.parse().ok()?;
    Some((until, lines.map(str::to_owned).collect()))
}

fn format_info(until: u64, names: &[String]) -> String {
    let mut text = format!("plati-do={until}\n");
    for name in names {
        text.push_str(name);
        text.push('\n');
    }
    text
}

/// Ulozeny certifikat, pokud je cely a jeste plati: certifikat, klic a jeho jmena.
fn load(dir: &Path) -> Option<(Vec<u8>, Vec<u8>, Vec<String>)> {
    let info = std::fs::read_to_string(dir.join(INFO_FILE)).ok()?;
    let (until, names) = parse_info(&info)?;
    if until <= unix_now() + RENEW_DAYS * 86400 {
        return None;
    }
    let cert = std::fs::read(dir.join(CERT_FILE)).ok()?;
    let key = std::fs::read(dir.join(KEY_FILE)).ok()?;
    Some((cert, key, names))
}

/// Vystavi novy certifikat pro `names` a ulozi ho do `dir`.
fn create(dir: &Path, names: &[String]) -> Result<(Vec<u8>, Vec<u8>)> {
    let key = rcgen::KeyPair::generate().context("novy klic")?;
    let mut params =
        rcgen::CertificateParams::new(names.to_vec()).context("jmena do certifikatu")?;
    let mut subject = rcgen::DistinguishedName::new();
    subject.push(rcgen::DnType::CommonName, "Hero Defense web");
    params.distinguished_name = subject;
    params.is_ca = rcgen::IsCa::ExplicitNoCa;
    params.key_usages = vec![rcgen::KeyUsagePurpose::DigitalSignature];
    params.extended_key_usages = vec![rcgen::ExtendedKeyUsagePurpose::ServerAuth];
    let now = time::OffsetDateTime::now_utc();
    // Den zpet: hodiny kamaradova pocitace mohou jit trochu jinak.
    params.not_before = now - time::Duration::days(1);
    let until = now + time::Duration::days(VALID_DAYS);
    params.not_after = until;
    let cert = params.self_signed(&key).context("podpis certifikatu")?;
    let cert_der = cert.der().to_vec();
    let key_der = key.serialize_der();

    std::fs::create_dir_all(dir).with_context(|| format!("slozka {}", dir.display()))?;
    for (file, bytes) in [(KEY_FILE, &key_der), (CERT_FILE, &cert_der)] {
        let path = dir.join(file);
        std::fs::write(&path, bytes).with_context(|| format!("zapis {}", path.display()))?;
    }
    let info = dir.join(INFO_FILE);
    let until = u64::try_from(until.unix_timestamp()).unwrap_or(0);
    std::fs::write(&info, format_info(until, names))
        .with_context(|| format!("zapis {}", info.display()))?;
    Ok((cert_der, key_der))
}

/// Otisk SHA-256, dvojice sestnactkovych cislic oddelene dvojteckou.
fn fingerprint(cert: &[u8]) -> String {
    let digest = ring::digest::digest(&ring::digest::SHA256, cert);
    let parts: Vec<String> = digest.as_ref().iter().map(|b| format!("{b:02X}")).collect();
    parts.join(":")
}

fn server_config(
    chain: Vec<CertificateDer<'static>>,
    key: PrivateKeyDer<'static>,
) -> Result<rustls::ServerConfig> {
    // `ring` rustls znaci jako zastaraly, protoze neumi vymenu klicu odolnou kvantovym pocitacum.
    // Nahrada (`aws-lc-rs`) chce na Windows CMake a NASM; pro stranku pro kamarady staci `ring`.
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let mut config = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .context("verze TLS")?
        .with_no_client_auth()
        .with_single_cert(chain, key)
        .map_err(|e| anyhow!("certifikat a klic k sobe nepatri: {e}"))?;
    // Jen HTTP/1.1: most `/ws` je obycejny WebSocket.
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(config)
}

/// Certifikat ze slozky `dir`, nebo novy pro `names`, kdyz tam zadny platny neni (nebo s `renew`).
pub fn identity(dir: &Path, names: &[String], renew: bool) -> Result<Identity> {
    let stored = if renew { None } else { load(dir) };
    let fresh = stored.is_none();
    let (cert, key, known) = match stored {
        Some(stored) => stored,
        None => {
            let (cert, key) = create(dir, names)?;
            (cert, key, names.to_vec())
        }
    };
    let missing = names
        .iter()
        .filter(|n| !known.iter().any(|k| k.eq_ignore_ascii_case(n)))
        .cloned()
        .collect();
    let fingerprint = fingerprint(&cert);
    let config = server_config(
        vec![CertificateDer::from(cert)],
        PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key)),
    )
    .with_context(|| {
        format!(
            "certifikat ve slozce {} nejde pouzit; smaz soubory hd-web.* nebo pust server s --tls-new",
            dir.display()
        )
    })?;
    Ok(Identity {
        config: Arc::new(config),
        fingerprint,
        cert_file: dir.join(CERT_FILE),
        own: true,
        fresh,
        missing,
    })
}

/// Certifikat a soukromy klic dodane zvenku, oba ve formatu PEM (`--tls-cert`, `--tls-key`).
/// Soubor s certifikatem ma obsahovat i mezilehle certifikaty, jak je dava Let's Encrypt
/// (`fullchain.pem`); klic je `privkey.pem`. Server je cte jen pri startu: po obnoveni
/// certifikatu je potreba ho pustit znovu.
pub fn provided(cert_file: &Path, key_file: &Path) -> Result<Identity> {
    let pem = std::fs::read(cert_file).with_context(|| format!("cteni {}", cert_file.display()))?;
    let chain = CertificateDer::pem_slice_iter(&pem)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| anyhow!("{}: {e:?}", cert_file.display()))?;
    let Some(leaf) = chain.first() else {
        bail!(
            "{} neobsahuje certifikat (ceka se soubor PEM, treba fullchain.pem)",
            cert_file.display()
        );
    };
    let fingerprint = fingerprint(leaf);
    let pem = std::fs::read(key_file).with_context(|| format!("cteni {}", key_file.display()))?;
    let key = PrivateKeyDer::from_pem_slice(&pem).map_err(|e| {
        anyhow!(
            "{} neobsahuje soukromy klic (ceka se soubor PEM, treba privkey.pem): {e:?}",
            key_file.display()
        )
    })?;
    let config = server_config(chain, key)
        .with_context(|| format!("certifikat {} nejde pouzit", cert_file.display()))?;
    Ok(Identity {
        config: Arc::new(config),
        fingerprint,
        cert_file: cert_file.to_path_buf(),
        own: false,
        fresh: false,
        missing: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "benilla-web-host-test-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|n| (*n).to_owned()).collect()
    }

    #[test]
    fn the_info_file_round_trips() {
        let list = names(&["localhost", "127.0.0.1", "26.1.2.3"]);
        let text = format_info(1_900_000_000, &list);
        assert_eq!(parse_info(&text), Some((1_900_000_000, list)));
        assert_eq!(parse_info("neco jineho"), None);
        assert_eq!(parse_info(""), None);
    }

    #[test]
    fn a_fingerprint_is_colon_separated_sha256() {
        let print = fingerprint(b"abc");
        assert_eq!(print.len(), 32 * 3 - 1);
        assert!(print.starts_with("BA:78:16:BF:8F:01:CF:EA"));
    }

    #[test]
    fn the_certificate_is_made_once_and_then_reused() {
        let dir = scratch("reuse");
        let first = identity(&dir, &names(&["localhost", "127.0.0.1"]), false).unwrap();
        assert!(first.fresh);
        assert!(first.missing.is_empty());
        for file in [CERT_FILE, KEY_FILE, INFO_FILE] {
            assert!(dir.join(file).is_file(), "{file}");
        }
        assert_eq!(first.config.alpn_protocols, vec![b"http/1.1".to_vec()]);

        // Druhe spusteni: stejny certifikat; nove jmeno se jen ohlasi.
        let second = identity(&dir, &names(&["localhost", "192.168.1.20"]), false).unwrap();
        assert!(!second.fresh);
        assert_eq!(second.fingerprint, first.fingerprint);
        assert_eq!(second.missing, names(&["192.168.1.20"]));

        // `--tls-new` vystavi jiny.
        let renewed = identity(&dir, &names(&["localhost", "192.168.1.20"]), true).unwrap();
        assert!(renewed.fresh);
        assert_ne!(renewed.fingerprint, first.fingerprint);
        assert!(renewed.missing.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// DER jako PEM s danym nadpisem.
    fn pem(label: &str, der: &[u8]) -> String {
        const DIGITS: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut text = String::new();
        for chunk in der.chunks(3) {
            let byte = |at: usize| u32::from(chunk.get(at).copied().unwrap_or(0));
            let bits = byte(0) << 16 | byte(1) << 8 | byte(2);
            for at in 0..4 {
                if at <= chunk.len() {
                    text.push(DIGITS[(bits >> (18 - 6 * at) & 63) as usize] as char);
                } else {
                    text.push('=');
                }
            }
        }
        let mut out = format!("-----BEGIN {label}-----\n");
        for line in text.as_bytes().chunks(64) {
            out.push_str(std::str::from_utf8(line).unwrap());
            out.push('\n');
        }
        out.push_str(&format!("-----END {label}-----\n"));
        out
    }

    #[test]
    fn a_certificate_from_outside_is_read_from_pem_files() {
        let dir = scratch("provided");
        let own = identity(&dir, &names(&["localhost"]), false).unwrap();
        assert!(own.own);
        let cert = pem("CERTIFICATE", &std::fs::read(dir.join(CERT_FILE)).unwrap());
        let key = pem("PRIVATE KEY", &std::fs::read(dir.join(KEY_FILE)).unwrap());
        let (cert_file, key_file) = (dir.join("fullchain.pem"), dir.join("privkey.pem"));
        // Druhy certifikat v souboru je mezilehly; otisk patri prvnimu.
        std::fs::write(&cert_file, format!("{cert}{cert}")).unwrap();
        std::fs::write(&key_file, &key).unwrap();

        let given = provided(&cert_file, &key_file).unwrap();
        assert!(!given.own);
        assert!(!given.fresh);
        assert!(given.missing.is_empty());
        assert_eq!(given.fingerprint, own.fingerprint);
        assert_eq!(given.cert_file, cert_file);
        assert_eq!(given.config.alpn_protocols, vec![b"http/1.1".to_vec()]);

        // Prohozene soubory, soubor bez certifikatu, chybejici soubor a cizi klic jsou chyby.
        assert!(provided(&key_file, &cert_file).is_err());
        std::fs::write(dir.join("prazdny.pem"), "nic").unwrap();
        assert!(provided(&dir.join("prazdny.pem"), &key_file).is_err());
        assert!(provided(&dir.join("neni.pem"), &key_file).is_err());
        let other = scratch("provided-other");
        identity(&other, &names(&["localhost"]), false).unwrap();
        let other_key = pem("PRIVATE KEY", &std::fs::read(other.join(KEY_FILE)).unwrap());
        std::fs::write(other.join("privkey.pem"), other_key).unwrap();
        assert!(provided(&cert_file, &other.join("privkey.pem")).is_err());
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&other);
    }

    #[test]
    fn an_expiring_or_damaged_certificate_is_replaced() {
        let dir = scratch("expiry");
        let first = identity(&dir, &names(&["localhost"]), false).unwrap();
        // Platnost konci za tyden: mene nez `RENEW_DAYS`.
        let soon = unix_now() + 7 * 86400;
        std::fs::write(
            dir.join(INFO_FILE),
            format_info(soon, &names(&["localhost"])),
        )
        .unwrap();
        let second = identity(&dir, &names(&["localhost"]), false).unwrap();
        assert!(second.fresh);
        assert_ne!(second.fingerprint, first.fingerprint);

        std::fs::remove_file(dir.join(KEY_FILE)).unwrap();
        let third = identity(&dir, &names(&["localhost"]), false).unwrap();
        assert!(third.fresh);

        // Klic, ktery k certifikatu nepatri, je chyba, ne tiche prepsani.
        std::fs::write(dir.join(KEY_FILE), b"tohle neni klic").unwrap();
        assert!(identity(&dir, &names(&["localhost"]), false).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
