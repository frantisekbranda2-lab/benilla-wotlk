use std::collections::HashMap;

use axum::body::to_bytes;
use axum::http::Request as HttpRequest;
use tower::ServiceExt;

use super::*;

/// Nahrazka archivu: jmeno (s `\`, malymi pismeny) a bajty.
struct Fake(HashMap<String, Vec<u8>>);

impl GameFiles for Fake {
    fn stat(&self, name: &str) -> Option<(u64, String)> {
        let bytes = self.0.get(&name.to_ascii_lowercase())?;
        Some((bytes.len() as u64, "archiv1".to_owned()))
    }

    fn read(&self, name: &str) -> Option<Vec<u8>> {
        self.0.get(&name.to_ascii_lowercase()).cloned()
    }

    fn index_json(&self) -> Option<Bytes> {
        Some(Bytes::from_static(br#"{"complete":false,"names":[]}"#))
    }

    fn locale_json(&self) -> String {
        r#"{"folder":"enUS"}"#.to_owned()
    }
}

fn fake(files: &[(&str, &[u8])]) -> Box<dyn GameFiles> {
    Box::new(Fake(
        files
            .iter()
            .map(|(name, bytes)| ((*name).to_owned(), bytes.to_vec()))
            .collect(),
    ))
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "benilla-web-host-test-zasoba-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn no_roots() -> Roots {
    Arc::new(Vec::new())
}

fn learned_keys(zasoba: &Zasoba) -> Vec<String> {
    zasoba.learned.lock().unwrap().keys.clone()
}

/// Zaznamy proudu: poradi v zadosti a bajty, nebo `None` u souboru, ktery neni.
fn records(mut body: &[u8]) -> Vec<(u32, Option<Vec<u8>>)> {
    let mut out = Vec::new();
    while !body.is_empty() {
        let index = u32::from_le_bytes(body[..4].try_into().unwrap());
        let len = u32::from_le_bytes(body[4..8].try_into().unwrap());
        body = &body[8..];
        if len == MISSING {
            out.push((index, None));
        } else {
            let (bytes, rest) = body.split_at(len as usize);
            out.push((index, Some(bytes.to_vec())));
            body = rest;
        }
    }
    out
}

#[test]
fn a_key_is_the_decoded_lower_case_path_of_one_file() {
    assert_eq!(
        key_of("/data/Interface%5CGlues%5CLogin.blp").as_deref(),
        Some("/data/interface/glues/login.blp")
    );
    assert_eq!(
        key_of("/hd/Interface/AddOns/HeroDefense/Core%20UI.lua").as_deref(),
        Some("/hd/interface/addons/herodefense/core ui.lua")
    );
    assert_eq!(
        key_of("/hd/__list/assets/Castle").as_deref(),
        Some("/hd/__list/assets/castle")
    );
    let long = format!("/data/{}", "a".repeat(MAX_KEY));
    for path in [
        "/",
        "/api/session",
        "/benilla_web_bg.wasm",
        // Sluzby `/data`, ne soubory.
        "/data/__zasoba",
        "/data/__index",
        "/data/__locale",
        // Cesta ven, jine nez ASCII, ridici znak, rozbite kodovani.
        "/data/a/../b",
        "/hd/assets/./x",
        "/data/%C5%99eka.blp",
        "/data/a%00b",
        "/data/%FF",
        long.as_str(),
    ] {
        assert_eq!(key_of(path), None, "{path}");
    }
}

#[test]
fn the_seed_list_splits_files_before_the_start_from_the_background() {
    let text = "# co klient potrebuje\n\
                /data/a.blp\n\
                \x20 /data/b.blp  \r\n\
                \n\
                ---\n\
                /hd/assets/c.glb\n\
                /data/a.blp\n\
                tohle neni klic\n\
                /data/__index\n\
                /DATA/Velke.blp\n\
                ---\n\
                /data/d.blp\n";
    let (keys, before, bad) = parse_seed(text);
    assert_eq!(
        keys,
        [
            "/data/a.blp",
            "/data/b.blp",
            "/hd/assets/c.glb",
            "/data/d.blp"
        ]
    );
    assert_eq!(before, 2);
    assert_eq!(bad, 3);

    // Bez delici cary je vsechno pred startem.
    let (keys, before, bad) = parse_seed("/data/a.blp\n/data/b.blp\n");
    assert_eq!((keys.len(), before, bad), (2, 2, 0));
    assert_eq!(parse_seed(""), (Vec::new(), 0, 0));
}

#[test]
fn the_manifest_tells_what_exists_and_what_the_client_seeks_in_vain() {
    let dir = scratch("manifest");
    let www = dir.join("www");
    let assets = dir.join("assets");
    // Na disku jinou velikosti pismen nez v klici: hleda se bez ohledu na ni.
    std::fs::create_dir_all(assets.join("Castle")).unwrap();
    std::fs::create_dir_all(&www).unwrap();
    let glb = assets.join("Castle").join("Castle.glb");
    std::fs::write(&glb, b"glb!").unwrap();
    std::fs::write(
        www.join(SEED_FILE),
        "/data/world/a.m2\n\
         /data/world/gone.m2\n\
         /hd/assets/castle/castle.glb\n\
         /hd/__list/assets/castle\n\
         ---\n\
         /data/sound/b.mp3\n\
         /hd/assets/nothing.glb\n",
    )
    .unwrap();
    let roots: Roots = Arc::new(vec![("assets", assets.clone())]);
    let files = fake(&[("world\\a.m2", b"model"), ("sound\\b.mp3", b"mp3")]);
    let zasoba = Zasoba::with_files(files, roots, &www, None);

    let first = zasoba.manifest();
    let keys: Vec<&str> = first.entries.iter().map(|e| e.0.as_str()).collect();
    assert_eq!(
        keys,
        [
            "/data/__index",
            "/data/__locale",
            "/data/world/a.m2",
            "/hd/assets/castle/castle.glb",
            "/hd/__list/assets/castle",
            "/data/sound/b.mp3",
        ]
    );
    assert_eq!(first.before, 5);
    assert_eq!(
        first.missing,
        ["/data/world/gone.m2", "/hd/assets/nothing.glb"]
    );
    assert_eq!(first.entries[2].1, 5);
    assert_eq!(first.entries[2].2, "archiv1");
    assert_eq!(first.entries[3].1, 4);
    assert_eq!(first.entries[5].1, 3);
    assert_eq!(
        zasoba.manifest_summary(),
        "3 souboru pred startem (0 MB), 1 na pozadi (0 MB), 2 klient hleda marne"
    );

    let json: serde_json::Value = serde_json::from_str(&first.json()).unwrap();
    assert_eq!(json["pred"], 5);
    assert_eq!(json["polozky"][2][0], "/data/world/a.m2");
    assert_eq!(json["polozky"][2][1], 5);
    assert_eq!(json["polozky"][2][2], "archiv1");
    assert_eq!(json["chybi"][1], "/hd/assets/nothing.glb");

    // Soubor se zmenil a ve slozce pribyl dalsi: zmeni se znacka souboru i vypisu, jinak nic.
    std::fs::write(&glb, b"novy model").unwrap();
    std::fs::write(assets.join("Castle").join("Vez.glb"), b"vez").unwrap();
    let second = zasoba.manifest();
    assert_eq!(second.entries[3].1, 10);
    assert_ne!(second.entries[4].2, first.entries[4].2);
    for at in [0, 1, 2, 5] {
        assert_eq!(second.entries[at], first.entries[at]);
    }
    // Soubor, ktery klient hledal marne, se objevil: uz neni mezi chybejicimi.
    std::fs::write(assets.join("Nothing.glb"), b"uz je").unwrap();
    let third = zasoba.manifest();
    assert_eq!(third.missing, ["/data/world/gone.m2"]);
    assert_eq!(third.entries[6].0, "/hd/assets/nothing.glb");
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn the_pack_carries_the_wanted_files_in_the_order_of_the_request() {
    let dir = scratch("pack");
    let big: Vec<u8> = (0..BATCH + 1000).map(|i| (i % 251) as u8).collect();
    let files = fake(&[
        ("a.blp", b"maly"),
        ("big.m2", &big),
        ("empty.txt", b""),
        ("z.lua", b"konec"),
    ]);
    let zasoba = Arc::new(Zasoba::with_files(files, no_roots(), &dir, None));
    let app = router(Arc::clone(&zasoba));
    let post = |body: String| {
        HttpRequest::post("/data/__zasoba")
            .body(Body::from(body))
            .unwrap()
    };

    let wanted = serde_json::json!({ "chci": [
        "/data/a.blp",
        "/data/neni.blp",
        "/data/big.m2",
        "/data/empty.txt",
        "/data/__locale",
        "/DATA/A.blp",
        "/etc/passwd",
        "/data/z.lua",
    ] });
    let response = app.clone().oneshot(post(wanted.to_string())).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let got = records(&body);
    let indexes: Vec<u32> = got.iter().map(|r| r.0).collect();
    assert_eq!(indexes, [0, 1, 2, 3, 4, 5, 6, 7]);
    assert_eq!(got[0].1.as_deref(), Some(&b"maly"[..]));
    assert_eq!(got[1].1, None);
    assert_eq!(got[2].1.as_deref(), Some(&big[..]));
    assert_eq!(got[3].1.as_deref(), Some(&b""[..]));
    assert_eq!(got[4].1.as_deref(), Some(&br#"{"folder":"enUS"}"#[..]));
    // Klic, ktery klicem neni, se necte vubec.
    assert_eq!(got[5].1, None);
    assert_eq!(got[6].1, None);
    assert_eq!(got[7].1.as_deref(), Some(&b"konec"[..]));

    // Prohlizec si rika o zabaleny proud: po rozbaleni je to totez.
    let packed = HttpRequest::post("/data/__zasoba")
        .header(header::ACCEPT_ENCODING, "gzip")
        .body(Body::from(wanted.to_string()))
        .unwrap();
    let response = app.clone().oneshot(packed).await.unwrap();
    assert_eq!(response.headers()[header::CONTENT_ENCODING], "gzip");
    let gzipped = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let mut unpacked = Vec::new();
    std::io::Read::read_to_end(
        &mut flate2::read::GzDecoder::new(&gzipped[..]),
        &mut unpacked,
    )
    .unwrap();
    assert_eq!(unpacked, body);

    // Seznam: totez, co vraci `manifest()`.
    let response = app
        .clone()
        .oneshot(
            HttpRequest::get("/data/__zasoba")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    assert_eq!(body, zasoba.manifest().json().as_bytes());

    // Zadost, ktera zadosti neni.
    let too_many = serde_json::json!({ "chci": vec!["/data/a.blp"; MAX_WANTED + 1] });
    for bad in [
        "tohle neni json".to_owned(),
        r#"{"chci":"/data/a.blp"}"#.to_owned(),
        r#"{"chci":[1]}"#.to_owned(),
        r#"{}"#.to_owned(),
        too_many.to_string(),
    ] {
        let response = app.clone().oneshot(post(bad)).await.unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn what_clients_ask_for_one_by_one_is_learned_and_kept_for_the_next_run() {
    let dir = scratch("learn");
    let www = dir.join("www");
    let state = dir.join("stav");
    std::fs::create_dir_all(&www).unwrap();
    std::fs::write(www.join(SEED_FILE), "/data/a.blp\n").unwrap();
    let files = || fake(&[("a.blp", b"a"), ("x.blp", b"xx")]);

    let first = Zasoba::with_files(files(), no_roots(), &www, Some(&state));
    first.learn("/data/x.blp".to_owned());
    first.learn("/data/x.blp".to_owned());
    first.learn("/data/neni.blp".to_owned());
    // Co je v seznamu u stranky, se neuci.
    first.learn("/data/a.blp".to_owned());
    assert_eq!(learned_keys(&first), ["/data/x.blp", "/data/neni.blp"]);
    let saved = std::fs::read_to_string(state.join(LEARNED_FILE)).unwrap();
    assert_eq!(saved, "/data/x.blp\n/data/neni.blp\n");
    // Nauceny soubor jde klientum hned, na pozadi; ten, ktery neni, mezi chybejici.
    let manifest = first.manifest();
    assert_eq!(manifest.before, 3);
    assert_eq!(
        manifest.entries[3],
        ("/data/x.blp".to_owned(), 2, "archiv1".to_owned())
    );
    assert_eq!(manifest.missing, ["/data/neni.blp"]);
    assert_eq!(
        first.manifest_summary(),
        "1 souboru pred startem (0 MB), 1 na pozadi (0 MB), 1 klient hleda marne; \
         2 souboru nauceno nad seznam u stranky"
    );
    drop(first);

    // Dalsi beh: seznam se nacte ze souboru; co do nej nepatri, se preskoci.
    std::fs::write(
        state.join(LEARNED_FILE),
        format!("{saved}/DATA/Velke.blp\n/data/__zasoba\nnesmysl\n/data/a.blp\n/data/x.blp\n"),
    )
    .unwrap();
    let second = Zasoba::with_files(files(), no_roots(), &www, Some(&state));
    assert_eq!(learned_keys(&second), ["/data/x.blp", "/data/neni.blp"]);
    second.learn("/hd/assets/y.glb".to_owned());
    assert!(std::fs::read_to_string(state.join(LEARNED_FILE))
        .unwrap()
        .ends_with("/data/x.blp\n/hd/assets/y.glb\n"));

    // Bez slozky se stavem si to server pamatuje jen do vypnuti.
    let third = Zasoba::with_files(files(), no_roots(), &dir.join("jinde"), None);
    third.learn("/data/x.blp".to_owned());
    assert_eq!(learned_keys(&third), ["/data/x.blp"]);
    assert_eq!(
        third.manifest_summary(),
        "0 souboru pred startem (0 MB), 1 na pozadi (0 MB), 0 klient hleda marne; \
         seznam u stranky chybi (zasoba.txt), 1 souboru nauceno"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_learned_list_has_a_ceiling() {
    let dir = scratch("ceiling");
    let zasoba = Zasoba::with_files(fake(&[]), no_roots(), &dir, None);
    for i in 0..MAX_LEARNED + 10 {
        zasoba.learn(format!("/data/{i}.blp"));
    }
    assert_eq!(learned_keys(&zasoba).len(), MAX_LEARNED);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn the_learn_layer_watches_requests_for_single_files() {
    let dir = scratch("layer");
    let zasoba = Arc::new(Zasoba::with_files(fake(&[]), no_roots(), &dir, None));
    let answer = |uri: axum::http::Uri| async move {
        if uri.path().contains("neni") {
            StatusCode::NOT_FOUND
        } else if uri.path().contains("rozbity") {
            StatusCode::INTERNAL_SERVER_ERROR
        } else {
            StatusCode::OK
        }
    };
    let app = Router::new()
        .route("/data/{*name}", get(answer).head(answer).post(answer))
        .route("/hd/{*path}", get(answer).head(answer))
        .layer(axum::middleware::from_fn_with_state(
            Arc::clone(&zasoba),
            learn,
        ));
    for (method, path) in [
        (Method::GET, "/data/Interface%5CGlues%5CA.blp"),
        (Method::HEAD, "/hd/assets/neni.glb"),
        (Method::GET, "/hd/__list/assets/castle"),
        // Tohle se neuci: chyba serveru, sluzba, jina metoda, opakovani.
        (Method::GET, "/data/rozbity.blp"),
        (Method::GET, "/data/__index"),
        (Method::POST, "/data/poslany.blp"),
        (Method::GET, "/data/interface%5Cglues%5Ca.blp"),
    ] {
        let request = HttpRequest::builder()
            .method(method)
            .uri(path)
            .body(Body::empty())
            .unwrap();
        app.clone().oneshot(request).await.unwrap();
    }
    assert_eq!(
        learned_keys(&zasoba),
        [
            "/data/interface/glues/a.blp",
            "/hd/assets/neni.glb",
            "/hd/__list/assets/castle",
        ]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_archive_tag_follows_the_content_and_not_the_time_of_the_file() {
    let dir = scratch("tag");
    let path = dir.join("patch.MPQ");
    let mut content = vec![7u8; 4000];
    std::fs::write(&path, &content).unwrap();
    let whole = archive_tag(&path, HASH_WHOLE);
    assert_eq!(whole.len(), 8);

    // Stejny obsah zapsany znovu (novy cas souboru) ma stejnou znacku.
    std::fs::write(&path, &content).unwrap();
    assert_eq!(archive_tag(&path, HASH_WHOLE), whole);

    // Maly archiv se cte cely: pozna se zmena kdekoli.
    content[2000] = 8;
    std::fs::write(&path, &content).unwrap();
    let changed = archive_tag(&path, HASH_WHOLE);
    assert_ne!(changed, whole);

    // Velky archiv (tady nad 1000 bajtu): delka a okraje.
    let edges = archive_tag(&path, 1000);
    content[2000] = 9;
    std::fs::write(&path, &content).unwrap();
    assert_eq!(archive_tag(&path, 1000), edges);
    content[3999] = 1;
    std::fs::write(&path, &content).unwrap();
    let tail = archive_tag(&path, 1000);
    assert_ne!(tail, edges);
    content[0] = 1;
    std::fs::write(&path, &content).unwrap();
    let head = archive_tag(&path, 1000);
    assert_ne!(head, tail);
    content.push(0);
    std::fs::write(&path, &content).unwrap();
    assert_ne!(archive_tag(&path, 1000), head);

    // Archiv, ktery nejde precist, dostane znacku, ktera se s nicim neshodne.
    assert!(archive_tag(&dir.join("neni.MPQ"), HASH_WHOLE).starts_with('x'));
    let _ = std::fs::remove_dir_all(&dir);
}
