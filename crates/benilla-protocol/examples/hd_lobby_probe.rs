//! Hero Defense: sonda lobby a instanci her bez grafiky (changelog 45).
//!
//! Tri ucty se prihlasi k mistnimu serveru a projdou lobby v menu i ve hre: pozvanka, zadost
//! o vstup, vstup dvou clenu jednoho lobby do stejne instance, treti hrac ve vlastni instanci,
//! pozvanka a zadost vyrizena ze hry, odchod z lobby ze hry do menu.
//!
//! ```text
//! HD_PROBE_A=ucet:heslo HD_PROBE_B=ucet:heslo HD_PROBE_C=ucet:heslo \
//!     cargo run -p benilla-protocol --example hd_lobby_probe
//! cargo run -p benilla-protocol --example hd_lobby_probe -- sql <ucet> <heslo>
//! ```
//!
//! `-- wiki <soubor>` stahne encyklopedii (changelog 50) z menu i ze hry, zapise ji do souboru
//! a zkontroluje jeji tvar (staci HD_PROBE_A).
//!
//! `-- feedback` posle feedback (changelog 58) z menu i ze hry po kusech jako okno Feedback
//! a zkontroluje odpovedi serveru vcetne odmitnuti (staci HD_PROBE_A). Ulozi dva feedbacky
//! a server jich uctu dovoli deset za hodinu: nejvys pet behu za hodinu.
//!
//! `-- hlasovani` projde hlasovani o startu a ukonceni hry (changelog 70 modulu serveru): dva
//! hraci v jednom lobby a jeden sam.
//!
//! Druhy tvar vypise prikaz SQL, ktery ucet zalozi v databazi `acore_auth` (pro zkusebni ucty
//! na mistnim serveru). Ucet bez postavy si sonda postavu zalozi sama.

use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};
use benilla_protocol::messages::CharCreateReq;
use benilla_protocol::{ServerPacket, SessionEvent, WorldSession, WORLD_PORT};
use benilla_srp::NormalizedString;

const HD_INSTANCE_MAP: u32 = 900;
const CHAT_TYPE_PARTY: u32 = 0x02;
const CHAT_TYPE_WHISPER: u32 = 0x07;

struct Bot {
    account: String,
    hero: String,
    guid: u64,
    session: WorldSession,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02X}")).collect()
}

fn connect(spec: &str, hero: &str, race: u8, class: u8) -> Result<Bot> {
    let (user, pass) = spec.split_once(':').context("ucet:heslo")?;
    let logon = benilla_protocol::logon("localhost", user, pass)?;
    let addr = logon
        .realms
        .first()
        .map(|r| r.address.clone())
        .unwrap_or_else(|| format!("localhost:{WORLD_PORT}"));
    let mut session = WorldSession::connect(
        &addr,
        user,
        logon.session_key,
        logon.realms.first().map_or(0, |r| r.id),
    )?;
    let mut chars = session.char_enum()?;
    if chars.is_empty() {
        let code = session.create_character(&CharCreateReq {
            name: hero.to_string(),
            race,
            class,
            gender: 0,
            skin: 0,
            face: 0,
            hair_style: 0,
            hair_color: 0,
            facial_hair: 0,
        })?;
        println!("sonda: {user} zaklada postavu {hero}, vysledek {code:#x}");
        chars = session.char_enum()?;
    }
    let c = chars.first().context("ucet nema postavu")?;
    session.take_glue_events();
    Ok(Bot {
        account: user.to_uppercase(),
        hero: c.name.clone(),
        guid: c.guid,
        session,
    })
}

/// Prikaz lobby z menu; vraci radky stavu (bez LB a LE).
fn menu(bot: &mut Bot, command: &str) -> Result<Vec<String>> {
    bot.session.hd_lobby(&format!("LB;{command}"))?;
    Ok(bot
        .session
        .take_glue_events()
        .into_iter()
        .filter_map(|e| match e {
            SessionEvent::HdData(line) if line != "LB" && line != "LE" => Some(line),
            _ => None,
        })
        .collect())
}

fn field(lines: &[String], kind: &str, index: usize) -> Option<String> {
    lines
        .iter()
        .find(|l| l.starts_with(&format!("{kind};")))
        .and_then(|l| l.split(';').nth(index).map(str::to_string))
}

fn count(lines: &[String], kind: &str) -> usize {
    lines.iter().filter(|l| l.starts_with(&format!("{kind};"))).count()
}

/// Vstup do sveta; vraci mapu ze `SMSG_LOGIN_VERIFY_WORLD`.
fn enter(bot: &mut Bot) -> Result<u32> {
    bot.session.set_read_timeout(None)?;
    bot.session.player_login(bot.guid)?;
    bot.session.set_active_mover(bot.guid)?;
    bot.session.set_read_timeout(Some(Duration::from_millis(200)))?;
    let deadline = Instant::now() + Duration::from_secs(40);
    while Instant::now() < deadline {
        match bot.session.recv() {
            Ok(ServerPacket::LoginVerifyWorld { map, .. }) => return Ok(map),
            Ok(ServerPacket::NewWorld { map, .. }) => {
                bot.session.worldport_ack()?;
                return Ok(map);
            }
            Ok(ServerPacket::CharacterLoginFailed { .. }) => bail!("{}: server vstup odmitl", bot.hero),
            _ => {}
        }
    }
    bail!("{}: do sveta se nedostal", bot.hero)
}

/// Radky addonu Hero Defense (bez predpony), ktere prijdou za `secs` sekund, a jestli prislo
/// `SMSG_LOGOUT_COMPLETE`.
fn game(bot: &mut Bot, secs: f32) -> (Vec<String>, bool) {
    let mut lines = Vec::new();
    let mut out = false;
    let deadline = Instant::now() + Duration::from_secs_f32(secs);
    while Instant::now() < deadline {
        match bot.session.recv() {
            Ok(ServerPacket::MessageChat(m)) => {
                if let Some(line) = m.text.strip_prefix("HD\t") {
                    lines.push(line.to_string());
                } else {
                    // Obycejny chat (sepot): pro kontrolu, ze dosel.
                    lines.push(format!("CHAT\t{}", m.text));
                }
            }
            Ok(ServerPacket::LogoutComplete) => {
                out = true;
                break;
            }
            _ => {}
        }
    }
    (lines, out)
}

fn say(bot: &mut Bot, command: &str) -> Result<()> {
    bot.session
        .send_addon_message(CHAT_TYPE_PARTY, None, &format!("HD\tLB;{command}"))
}

/// Kdo je podle radku O (hraci v instanci mimo hru u hradu) videt.
fn sees(lines: &[String], hero: &str) -> bool {
    lines
        .iter()
        .any(|l| l.starts_with("OL;") && l.contains(&format!("{hero}:")))
}

struct Tally {
    bad: u32,
}

impl Tally {
    fn check(&mut self, ok: bool, what: &str) {
        println!("{} {what}", if ok { "ok   " } else { "CHYBA" });
        if !ok {
            self.bad += 1;
        }
    }
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("sql") {
        let (user, pass) = (args.get(2).context("ucet")?, args.get(3).context("heslo")?);
        let (salt, verifier) = benilla_srp::generate_account(
            &NormalizedString::new(user).map_err(|_| anyhow::anyhow!("jmeno uctu"))?,
            &NormalizedString::new(pass).map_err(|_| anyhow::anyhow!("heslo"))?,
        );
        println!(
            "INSERT INTO account (username, salt, verifier, expansion) VALUES ('{}', 0x{}, 0x{}, 2);",
            user.to_uppercase(),
            hex(&salt),
            hex(&verifier),
        );
        return Ok(());
    }

    let spec = |name: &str| std::env::var(name).with_context(|| format!("nastav {name}=ucet:heslo"));

    // `drz <vterin> <ucet>`: B a C zustanou v menu jako spoluhraci pro zkousku klientem. B pozve
    // dany ucet do sveho lobby (a prijme jeho pripadnou zadost), C si zalozi vlastni lobby.
    if args.get(1).map(String::as_str) == Some("drz") {
        let secs: u64 = args.get(2).context("vterin")?.parse()?;
        let target = args.get(3).context("ucet")?.to_uppercase();
        let mut b = connect(&spec("HD_PROBE_B")?, "Sondab", 3, 3)?;
        let mut c = connect(&spec("HD_PROBE_C")?, "Sondac", 1, 8)?;
        let (hero_b, hero_c) = (b.hero.clone(), c.hero.clone());
        menu(&mut b, &format!("H;{hero_b}"))?;
        menu(&mut c, &format!("H;{hero_c}"))?;
        menu(&mut c, "N")?;
        let end = Instant::now() + Duration::from_secs(secs);
        let mut last = String::new();
        while Instant::now() < end {
            let st = menu(&mut b, &format!("I;{target}"))?;
            if st.iter().any(|l| l.starts_with(&format!("LQ;{target};"))) {
                menu(&mut b, &format!("Y;{target}"))?;
            }
            menu(&mut c, "S")?;
            let now = st.iter().filter(|l| l.starts_with("LS;") || l.starts_with("LM;")).cloned().collect::<Vec<_>>().join(" | ");
            if now != last {
                println!("sonda drz: {now}");
                last = now;
            }
            std::thread::sleep(Duration::from_secs(2));
        }
        return Ok(());
    }
    // `wiki <soubor>`: encyklopedie (changelog 50). Z menu stahne vsechny ctyri zalozky a detail kazde
    // polozky, zapise je do souboru a zkontroluje tvar; pak totez jednou ze hry prikazem addonu.
    if args.get(1).map(String::as_str) == Some("wiki") {
        let path = args.get(2).context("soubor")?;
        let mut a = connect(&spec("HD_PROBE_A")?, "Sondaa", 1, 1)?;
        let mut t = Tally { bad: 0 };
        let mut dump = String::new();
        let ask = |bot: &mut Bot, command: &str| -> Result<Vec<String>> {
            bot.session.hd_lobby(&format!("W;{command}"))?;
            Ok(bot
                .session
                .take_glue_events()
                .into_iter()
                .filter_map(|e| match e {
                    // Jen radky encyklopedie (v menu chodi i jine, treba seznam postav).
                    SessionEvent::HdData(line) if line.starts_with('W') => Some(line),
                    _ => None,
                })
                .collect())
        };
        let mut longest = 0;
        let (mut entries, mut details, mut links, mut dead) = (0, 0, 0, 0);
        for tab in 1..=4 {
            let list = ask(&mut a, &format!("L;{tab}"))?;
            t.check(
                list.first().map(String::as_str) == Some(&format!("WB;{tab}")[..])
                    && list.last().map(String::as_str) == Some(&format!("WX;{tab}")[..]),
                &format!("zalozka {tab}: seznam ma zacatek a konec"),
            );
            let ids: Vec<String> = list
                .iter()
                .filter(|l| l.starts_with("WE;"))
                .filter_map(|l| l.split(';').nth(1).map(str::to_string))
                .filter(|id| !id.is_empty())
                .collect();
            t.check(ids.len() >= 10, &format!("zalozka {tab}: {} polozek", ids.len()));
            t.check(list.iter().filter(|l| l.starts_with("WE;")).all(|l| l.split(';').count() == 7), &format!("zalozka {tab}: radky seznamu maji 7 poli"));
            entries += ids.len();
            for l in &list {
                longest = longest.max(l.len());
                dump.push_str(l);
                dump.push('\n');
            }
            for id in &ids {
                let d = ask(&mut a, &format!("D;{tab};{id}"))?;
                let ok = d.first().is_some_and(|l| l.starts_with(&format!("WDB;{tab};{id};")))
                    && d.last().map(String::as_str) == Some(&format!("WDX;{tab};{id}")[..])
                    && d.len() >= 4;
                if ok {
                    details += 1;
                } else {
                    println!("sonda wiki: polozka {tab}/{id} nema detail");
                }
                for l in &d {
                    longest = longest.max(l.len());
                    if let Some(rest) = l.strip_prefix("WDL;") {
                        links += 1;
                        let target = rest.split(';').next().unwrap_or("");
                        if !ids.iter().any(|i| i == target) {
                            dead += 1;
                            println!("sonda wiki: odkaz {tab}/{id} -> {target} nikam nevede");
                        }
                    }
                    dump.push_str("    ");
                    dump.push_str(l);
                    dump.push('\n');
                }
            }
        }
        std::fs::write(path, &dump)?;
        t.check(details == entries, &format!("detail ma vsech {entries} polozek ({details})"));
        t.check(dead == 0, &format!("vsech {links} odkazu vede na polozku"));
        t.check(longest <= 240, &format!("nejdelsi radek {longest} znaku se vejde do zpravy addonu"));
        t.check(!dump.contains('|'), "v textech neni svislitko");
        let unknown = ask(&mut a, "D;1;nic")?;
        t.check(unknown.is_empty(), "neznama polozka: jen konec odpovedi");
        let state = menu(&mut a, "S")?;
        t.check(field(&state, "LS", 1).is_some(), "lobby po encyklopedii odpovida dal");

        // Ze hry: seznam jednotek a detail prvni jednotky prikazem addonu.
        t.check(enter(&mut a)? == HD_INSTANCE_MAP, "A je ve hre");
        game(&mut a, 3.0);
        a.session.send_addon_message(CHAT_TYPE_PARTY, None, "HD\tW;L;1")?;
        let (lines, _) = game(&mut a, 3.0);
        let got = lines.iter().filter(|l| l.starts_with("WE;")).count();
        t.check(lines.iter().any(|l| l == "WB;1") && lines.iter().any(|l| l == "WX;1") && got >= 100, &format!("ze hry: seznam jednotek ({got} radku)"));
        a.session.send_addon_message(CHAT_TYPE_PARTY, None, "HD\tW;D;1;u90300")?;
        let (lines, _) = game(&mut a, 2.0);
        t.check(
            lines.iter().any(|l| l.starts_with("WDB;1;u90300;")) && lines.iter().any(|l| l == "WDX;1;u90300")
                && lines.iter().any(|l| l.starts_with("WDL;u90301;")),
            "ze hry: detail jednotky se stromem vylepseni",
        );
        println!("sonda wiki: {entries} polozek, {links} odkazu, nejdelsi radek {longest}, vypis v {path}");
        if t.bad > 0 {
            bail!("sonda wiki: {} kontrol neproslo", t.bad);
        }
        println!("sonda wiki: vse v poradku");
        return Ok(());
    }

    // `feedback`: feedback z beta testovani (changelog 58, protokol v `hd_feedback.h` modulu
    // serveru). Posila ho po kusech jako okno Feedback: `B;druh`, `T;text`, `N` (konec radku)
    // a `E`; odpoved (`FB;OK` nebo `FB;X;duvod`) prijde jen na `E`. Co server ulozil, je
    // v tabulce `hd_feedback` databaze postav a na strance spravy.
    if args.get(1).map(String::as_str) == Some("feedback") {
        // Server dovoli uctu jeden feedback za tuto dobu.
        const GAP: Duration = Duration::from_secs(31);
        let mut a = connect(&spec("HD_PROBE_A")?, "Sondaa", 1, 1)?;
        let mut t = Tally { bad: 0 };
        // Cely feedback z menu; vraci radky odpovedi (v menu chodi i jine, treba konec LE).
        let menu_send = |bot: &mut Bot, kind: u8, lines: &[&str]| -> Result<Vec<String>> {
            let mut commands = vec![format!("B;{kind}")];
            for (i, line) in lines.iter().enumerate() {
                if i > 0 {
                    commands.push("N".to_string());
                }
                commands.push(format!("T;{line}"));
            }
            commands.push("E".to_string());
            let mut answers = Vec::new();
            for command in commands {
                bot.session.hd_lobby(&format!("FB;{command}"))?;
                answers.extend(bot.session.take_glue_events().into_iter().filter_map(|e| match e {
                    SessionEvent::HdData(line) if line.starts_with("FB;") => Some(line),
                    _ => None,
                }));
            }
            Ok(answers)
        };
        let only = |answers: &[String], start: &str| answers.len() == 1 && answers[0].starts_with(start);

        // ---- menu ---------------------------------------------------------------------------
        a.session.hd_lobby("FB;E")?;
        let orphan: Vec<String> = a
            .session
            .take_glue_events()
            .into_iter()
            .filter_map(|e| match e {
                SessionEvent::HdData(line) if line.starts_with("FB;") => Some(line),
                _ => None,
            })
            .collect();
        t.check(only(&orphan, "FB;X;"), "menu: konec bez zacatku server odmitne");
        let short = menu_send(&mut a, 4, &["kratke"])?;
        t.check(only(&short, "FB;X;Napis"), "menu: kratky text server odmitne");
        // 25 radku po 180 bajtech je vic, nez server prijme (4000 bajtu).
        let piece = "x".repeat(180);
        let too_long = menu_send(&mut a, 1, &[piece.as_str(); 25])?;
        t.check(only(&too_long, "FB;X;Feedback je moc dlouhy"), "menu: moc dlouhy text server odmitne");

        let lines = [
            "Sonda z menu: žluťoučký kůň úpěl ďábelské ódy; středník, 'apostrof' a \\ zpětné lomítko.",
            "Druhý řádek s řídicím znakem \u{1} uprostřed.",
        ];
        let mut stored = menu_send(&mut a, 2, &lines)?;
        if only(&stored, "FB;X;Dalsi") {
            println!("sonda feedback: ucet poslal feedback pred chvili, cekam {} s", GAP.as_secs());
            std::thread::sleep(GAP);
            stored = menu_send(&mut a, 2, &lines)?;
        }
        t.check(only(&stored, "FB;OK"), &format!("menu: feedback o dvou radcich ulozen ({stored:?})"));
        let again = menu_send(&mut a, 2, &lines)?;
        t.check(only(&again, "FB;X;Dalsi"), "menu: druhy feedback do pul minuty server odmitne");
        let state = menu(&mut a, "S")?;
        t.check(field(&state, "LS", 1).is_some(), "lobby po feedbacku odpovida dal");

        // ---- hra ----------------------------------------------------------------------------
        t.check(enter(&mut a)? == HD_INSTANCE_MAP, "A je ve hre");
        game(&mut a, 3.0);
        let game_send = |bot: &mut Bot, kind: u8, text: &str| -> Result<Vec<String>> {
            for command in [format!("B;{kind}"), format!("T;{text}"), "E".to_string()] {
                bot.session
                    .send_addon_message(CHAT_TYPE_PARTY, None, &format!("HD\tFB;{command}"))?;
            }
            let (lines, _) = game(bot, 3.0);
            Ok(lines.into_iter().filter(|l| l.starts_with("FB;")).collect())
        };
        let early = game_send(&mut a, 1, "Sonda ze hry: tohle je moc brzy po feedbacku z menu.")?;
        t.check(only(&early, "FB;X;Dalsi"), "hra: limit je spolecny pro menu i hru");
        std::thread::sleep(GAP);
        let in_game = game_send(&mut a, 3, "Sonda ze hry: feedback od hrdiny ve světě mimo hru.")?;
        t.check(only(&in_game, "FB;OK"), &format!("hra: feedback ulozen ({in_game:?})"));

        if t.bad > 0 {
            bail!("sonda feedback: {} kontrol neproslo", t.bad);
        }
        println!("sonda feedback: vse v poradku (v tabulce hd_feedback pribyly feedbacky uctu {})", a.account);
        return Ok(());
    }

    let mut a = connect(&spec("HD_PROBE_A")?, "Sondaa", 1, 1)?;
    let mut b = connect(&spec("HD_PROBE_B")?, "Sondab", 3, 3)?;
    let mut c = connect(&spec("HD_PROBE_C")?, "Sondac", 1, 8)?;
    println!("sonda: A {} / {}, B {} / {}, C {} / {}", a.account, a.hero, b.account, b.hero, c.account, c.hero);
    let mut t = Tally { bad: 0 };

    // `hlasovani`: start a ukonceni hry hlasovanim (changelog 70 modulu serveru). A a B v jednom
    // lobby: start navrhne A a projde az hlasem B, ukonceni neprojde s hlasem proti a projde
    // s hlasem pro. C je ve hre sam: spousti i ukoncuje bez hlasovani.
    if args.get(1).map(String::as_str) == Some("hlasovani") {
        let hd = |bot: &mut Bot, command: &str| bot.session.send_addon_message(CHAT_TYPE_PARTY, None, &format!("HD\t{command}"));
        // Posledni radek daneho druhu, rozdeleny na pole.
        let last = |lines: &[String], kind: &str| -> Vec<String> {
            lines.iter().rev().find(|l| l.starts_with(&format!("{kind};")))
                .map(|l| l.split(';').map(str::to_string).collect()).unwrap_or_default()
        };
        let at = |f: &[String], i: usize| f.get(i).cloned().unwrap_or_default();
        let (hero_a, hero_b) = (a.hero.clone(), b.hero.clone());
        menu(&mut a, &format!("H;{hero_a}"))?;
        menu(&mut b, &format!("H;{hero_b}"))?;
        let st = menu(&mut a, &format!("I;{}", b.account))?;
        let lobby = field(&st, "LS", 1).unwrap_or_default();
        let st = menu(&mut b, &format!("A;{lobby}"))?;
        t.check(count(&st, "LM") == 2, "A a B jsou v jednom lobby");
        enter(&mut a)?;
        enter(&mut b)?;
        game(&mut a, 3.0);
        game(&mut b, 1.0);
        hd(&mut a, "join")?;
        hd(&mut b, "join")?;
        game(&mut a, 2.0);
        game(&mut b, 0.5);
        hd(&mut a, "start")?;
        let (lb, _) = game(&mut b, 2.5);
        let pz = last(&lb, "PZ");
        t.check(at(&pz, 4) == "S" && at(&pz, 8) == "2" && at(&pz, 11) == "0", &format!("start: B vidi hlasovani o startu, potreba 2, hra nebezi ({pz:?})"));
        let s = last(&lb, "S");
        t.check(at(&s, 1) == "L", "start: po navrhu A je porad lobby");
        hd(&mut b, "PV;1")?;
        let (la, _) = game(&mut a, 4.0);
        let s = last(&la, "S");
        t.check(!s.is_empty() && at(&s, 1) != "L", &format!("start: po hlasu B hra bezi (faze {})", at(&s, 1)));
        let pz = last(&la, "PZ");
        t.check(at(&pz, 4) == "0" && at(&pz, 11) == "1", &format!("start: hlasovani skoncilo, hra bezi ({pz:?})"));
        game(&mut b, 0.5);

        hd(&mut a, "end")?;
        let (lb, _) = game(&mut b, 2.5);
        let pz = last(&lb, "PZ");
        t.check(at(&pz, 4) == "E" && at(&pz, 5) == hero_a, &format!("konec: B vidi hlasovani o ukonceni od A ({pz:?})"));
        hd(&mut b, "PV;0")?;
        let (la, _) = game(&mut a, 2.5);
        let (pz, s) = (last(&la, "PZ"), last(&la, "S"));
        t.check(at(&pz, 4) == "0" && at(&pz, 11) == "1" && at(&s, 1) != "L", &format!("konec: s hlasem proti hra bezi dal ({pz:?})"));
        game(&mut b, 0.5);
        hd(&mut b, "end")?;
        let (la, _) = game(&mut a, 2.5);
        let pz = last(&la, "PZ");
        t.check(at(&pz, 4) == "E" && at(&pz, 5) == hero_b, &format!("konec: A vidi hlasovani o ukonceni od B ({pz:?})"));
        hd(&mut a, "PV;1")?;
        let (lb, _) = game(&mut b, 4.0);
        let s = last(&lb, "S");
        t.check(at(&s, 1) == "L", &format!("konec: po hlasu A hra skoncila (faze {})", at(&s, 1)));

        // C sam ve vlastni instanci.
        let hero_c = c.hero.clone();
        menu(&mut c, &format!("H;{hero_c}"))?;
        enter(&mut c)?;
        game(&mut c, 3.0);
        hd(&mut c, "join")?;
        game(&mut c, 1.5);
        hd(&mut c, "start")?;
        let (lc, _) = game(&mut c, 3.0);
        let s = last(&lc, "S");
        t.check(!s.is_empty() && at(&s, 1) != "L", &format!("sam: start bez hlasovani (faze {})", at(&s, 1)));
        t.check(!lc.iter().any(|l| l.starts_with("PZ;") && l.split(';').nth(4) == Some("S")), "sam: zadne hlasovani o startu");
        hd(&mut c, "end")?;
        let (lc, _) = game(&mut c, 3.0);
        let s = last(&lc, "S");
        t.check(at(&s, 1) == "L", &format!("sam: ukonceni bez hlasovani (faze {})", at(&s, 1)));
        println!("sonda hlasovani: chyb {}", t.bad);
        std::process::exit(if t.bad == 0 { 0 } else { 1 });
    }

    // ---- menu: pozvanka -------------------------------------------------------------------
    let hero_a = a.hero.clone();
    let st = menu(&mut a, &format!("H;{hero_a}"))?;
    t.check(field(&st, "LS", 1).as_deref() == Some("0"), "A zacina bez lobby");
    let hero_b = b.hero.clone();
    menu(&mut b, &format!("H;{hero_b}"))?;
    let hero_c = c.hero.clone();
    menu(&mut c, &format!("H;{hero_c}"))?;

    let st = menu(&mut a, &format!("I;{}", b.account))?;
    let lobby = field(&st, "LS", 1).unwrap_or_default();
    t.check(lobby != "0" && !lobby.is_empty(), "pozvani zalozilo lobby A");
    t.check(field(&st, "LS", 3).as_deref() == Some("1"), "A lobby vede");
    t.check(
        st.iter().any(|l| l.starts_with(&format!("LO;{};{hero_b};", b.account)) && l.ends_with(";1;0")),
        "A vidi B online s hrdinou a znackou pozvan",
    );
    // Pratele (changelog 47): posledni pole radku LO.
    let st = menu(&mut a, &format!("F;{}", b.account))?;
    t.check(
        st.iter().any(|l| l.starts_with(&format!("LO;{};", b.account)) && l.ends_with(";1;1")),
        "A pridal B do pratel",
    );
    let st = menu(&mut b, "S")?;
    t.check(field(&st, "LI", 1).as_deref() == Some(lobby.as_str()), "B ma pozvanku");
    let st = menu(&mut b, &format!("A;{lobby}"))?;
    t.check(field(&st, "LS", 1).as_deref() == Some(lobby.as_str()) && count(&st, "LM") == 2, "B prijal, lobby ma 2 cleny");
    t.check(count(&st, "LI") == 0, "pozvanka po prijeti zmizela");

    // ---- menu: zadost o vstup a zamitnuti -------------------------------------------------
    let st = menu(&mut c, &format!("J;{lobby}"))?;
    t.check(st.iter().any(|l| l.starts_with(&format!("LL;{lobby};")) && l.ends_with(";1")), "C vidi lobby se znackou zadano");
    let st = menu(&mut a, "S")?;
    t.check(field(&st, "LQ", 1).as_deref() == Some(c.account.as_str()), "A vidi zadost C");
    let st = menu(&mut b, "S")?;
    t.check(count(&st, "LQ") == 0, "B (neni vlastnik) zadost nevidi");
    menu(&mut a, &format!("X;{}", c.account))?;
    let st = menu(&mut c, "S")?;
    t.check(count(&st, "LN") == 1, "C dostal hlasku o zamitnuti");
    t.check(field(&st, "LS", 1).as_deref() == Some("0"), "C zustal bez lobby");

    // ---- vstup do hry: A a B ve stejne instanci, C v jine -----------------------------------
    let map = enter(&mut a)?;
    t.check(map == HD_INSTANCE_MAP, &format!("A vstoupil na mapu instance (mapa {map})"));
    let map = enter(&mut b)?;
    t.check(map == HD_INSTANCE_MAP, &format!("B vstoupil na mapu instance (mapa {map})"));
    let map = enter(&mut c)?;
    t.check(map == HD_INSTANCE_MAP, &format!("C vstoupil na mapu instance (mapa {map})"));
    let (la, _) = game(&mut a, 6.0);
    let (lc, _) = game(&mut c, 6.0);
    t.check(la.iter().any(|l| l.starts_with("S;")), "A dostava stav hry od hradu");
    t.check(sees(&la, &b.hero), "A vidi B ve sve instanci");
    t.check(!sees(&la, &c.hero), "A nevidi C (jina instance)");
    t.check(lc.iter().any(|l| l.starts_with("S;")), "C dostava stav hry od sveho hradu");
    t.check(!sees(&lc, &a.hero) && !sees(&lc, &b.hero), "C nevidi A ani B");
    game(&mut b, 0.5);

    // ---- sepot mezi instancemi, i hraci s pravy spravce hry (ucet A je ma) ----------------------
    let hero_a = a.hero.clone();
    c.session.send_chat_kind(CHAT_TYPE_WHISPER, Some(&hero_a), "sonda sepot")?;
    let (la, _) = game(&mut a, 3.0);
    t.check(
        la.iter().any(|l| l == "CHAT\tsonda sepot"),
        "A (spravce hry) dostal sepot od C z jine instance",
    );

    // ---- ze hry: okno Hraci (seznam online a pratele), odebrani pritele -----------------------
    say(&mut a, "S")?;
    let (la, _) = game(&mut a, 3.0);
    t.check(
        la.iter().any(|l| l.starts_with("LBB;")) && la.iter().any(|l| l == "LBE"),
        "A ve hre dostal seznamy okna Hraci",
    );
    t.check(
        la.iter().any(|l| l.starts_with(&format!("LBO;{};", b.account)) && l.ends_with(";1"))
            && la.iter().any(|l| l.starts_with(&format!("LBO;{};", c.account)) && l.ends_with(";0")),
        "A ve hre vidi B (pritel) a C online",
    );
    t.check(
        la.iter().filter(|l| l.starts_with("LBF;")).count() == 1
            && la.iter().any(|l| l.starts_with(&format!("LBF;{};{};", b.account, b.hero))),
        "A ve hre vidi B v seznamu pratel",
    );
    say(&mut a, &format!("U;{}", b.account))?;
    let (la, _) = game(&mut a, 3.0);
    t.check(
        la.iter().any(|l| l == "LBE") && !la.iter().any(|l| l.starts_with("LBF;")),
        "A ve hre odebral B z pratel",
    );

    // ---- ze hry: zadost o vstup, prijeti, pozvanka, odchod do menu --------------------------
    say(&mut c, &format!("J;{lobby}"))?;
    let (la, _) = game(&mut a, 4.0);
    t.check(la.iter().any(|l| l.starts_with(&format!("LBQ;{};", c.account))), "A ve hre dostal zadost C");
    say(&mut a, &format!("Y;{}", c.account))?;
    let (lc, _) = game(&mut c, 4.0);
    t.check(lc.iter().any(|l| l.starts_with(&format!("LBI;{lobby};"))), "C ve hre dostal pozvanku (prijeta zadost)");
    say(&mut c, &format!("A;{lobby}"))?;
    let (_, out) = game(&mut c, 8.0);
    t.check(out, "C po prijeti odesel ze hry do menu");
    c.session.set_read_timeout(None)?;
    let st = menu(&mut c, "S")?;
    t.check(field(&st, "LS", 1).as_deref() == Some(lobby.as_str()) && count(&st, "LM") == 3, "C je v lobby A, lobby ma 3 cleny");
    t.check(field(&st, "LS", 4).as_deref() == Some("2"), "stav lobby ukazuje 2 hrace ve hre");
    let map = enter(&mut c)?;
    t.check(map == HD_INSTANCE_MAP, "C vstoupil do bezici instance lobby");
    let (la, _) = game(&mut a, 6.0);
    t.check(sees(&la, &c.hero), "A ted vidi C ve sve instanci");

    say(&mut b, "L")?;
    let (_, out) = game(&mut b, 8.0);
    t.check(out, "B po odchodu z lobby odesel ze hry do menu");
    b.session.set_read_timeout(None)?;
    let st = menu(&mut b, "S")?;
    t.check(field(&st, "LS", 1).as_deref() == Some("0"), "B je bez lobby");
    let map = enter(&mut b)?;
    t.check(map == HD_INSTANCE_MAP, "B vstoupil znovu (vlastni lobby)");
    let (lb, _) = game(&mut b, 6.0);
    t.check(!sees(&lb, &a.hero) && !sees(&lb, &c.hero), "B je ve vlastni instanci, A ani C nevidi");
    let (la, _) = game(&mut a, 3.0);
    t.check(!sees(&la.iter().rev().take(6).cloned().collect::<Vec<_>>(), &b.hero), "A uz B nevidi");

    println!("sonda: chyb {}", t.bad);
    std::process::exit(if t.bad == 0 { 0 } else { 1 });
}
