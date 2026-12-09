use std::net::SocketAddr;

use axum::body::Body;
use axum::http::Request as HttpRequest;
use tower::ServiceExt;

use super::*;

fn ip(text: &str) -> IpAddr {
    text.parse().unwrap()
}

// --- brzda hadani hesla -----------------------------------------------------------------------------

#[test]
fn the_third_wrong_attempt_locks_for_two_minutes_and_every_next_third_for_fifteen() {
    assert_eq!(LOCK_EVERY, 3);
    assert_eq!(LOCK_FIRST, Duration::from_secs(120));
    assert_eq!(LOCK_NEXT, Duration::from_secs(900));
    let mut limits = Limits::default();
    let who = ip("26.1.2.3");
    let mut now = Instant::now();
    for _ in 0..2 {
        assert_eq!(limits.begin(who, now), Ok(()));
        assert_eq!(limits.end(who, now, Verdict::Wrong), None);
    }
    assert_eq!(limits.begin(who, now), Ok(()));
    assert_eq!(limits.end(who, now, Verdict::Wrong), Some(LOCK_FIRST));
    assert_eq!(limits.begin(who, now), Err(Refusal::Locked(LOCK_FIRST)));
    // Zamcena adresa neblokuje ostatni.
    assert_eq!(limits.begin(ip("26.9.9.9"), now), Ok(()));
    // Vterinu pred koncem zamceni to jeste nejde.
    let almost = now + LOCK_FIRST - Duration::from_secs(1);
    assert_eq!(
        limits.begin(who, almost),
        Err(Refusal::Locked(Duration::from_secs(1)))
    );

    // Po zamceni dva pokusy volne, treti (celkem sesty) zamkne na ctvrt hodiny.
    now += LOCK_FIRST;
    for _ in 0..2 {
        assert_eq!(limits.begin(who, now), Ok(()));
        assert_eq!(limits.end(who, now, Verdict::Wrong), None);
    }
    assert_eq!(limits.begin(who, now), Ok(()));
    assert_eq!(limits.end(who, now, Verdict::Wrong), Some(LOCK_NEXT));
    assert_eq!(limits.begin(who, now), Err(Refusal::Locked(LOCK_NEXT)));

    // A dal stejne: kazdy treti spatny pokus zase ctvrt hodiny.
    now += LOCK_NEXT;
    for _ in 0..2 {
        assert_eq!(limits.begin(who, now), Ok(()));
        assert_eq!(limits.end(who, now, Verdict::Wrong), None);
    }
    assert_eq!(limits.begin(who, now), Ok(()));
    assert_eq!(limits.end(who, now, Verdict::Wrong), Some(LOCK_NEXT));
}

#[test]
fn a_right_password_after_a_lock_starts_from_two_minutes_again() {
    let mut limits = Limits::default();
    let who = ip("10.0.0.7");
    let mut now = Instant::now();
    for _ in 0..LOCK_EVERY {
        limits.begin(who, now).unwrap();
        limits.end(who, now, Verdict::Wrong);
    }
    now += LOCK_FIRST;
    limits.begin(who, now).unwrap();
    assert_eq!(limits.end(who, now, Verdict::Ok), None);
    for _ in 0..LOCK_EVERY - 1 {
        limits.begin(who, now).unwrap();
        assert_eq!(limits.end(who, now, Verdict::Wrong), None);
    }
    limits.begin(who, now).unwrap();
    assert_eq!(limits.end(who, now, Verdict::Wrong), Some(LOCK_FIRST));
}

#[test]
fn a_right_password_clears_the_count_and_a_dead_server_does_not_count() {
    let mut limits = Limits::default();
    let who = ip("192.168.1.20");
    let now = Instant::now();
    for _ in 0..LOCK_EVERY - 1 {
        limits.begin(who, now).unwrap();
        limits.end(who, now, Verdict::Wrong);
    }
    limits.begin(who, now).unwrap();
    assert_eq!(limits.end(who, now, Verdict::Unavailable), None);
    assert_eq!(limits.count(who), LOCK_EVERY - 1);
    limits.begin(who, now).unwrap();
    assert_eq!(limits.end(who, now, Verdict::Ok), None);
    assert_eq!(limits.count(who), 0);
    for _ in 0..LOCK_EVERY - 1 {
        limits.begin(who, now).unwrap();
        assert_eq!(limits.end(who, now, Verdict::Wrong), None);
    }
}

#[test]
fn old_failures_are_forgotten() {
    let mut limits = Limits::default();
    let who = ip("192.168.1.21");
    let mut now = Instant::now();
    for _ in 0..LOCK_EVERY - 1 {
        limits.begin(who, now).unwrap();
        limits.end(who, now, Verdict::Wrong);
    }
    now += FORGET_AFTER;
    limits.begin(who, now).unwrap();
    assert_eq!(limits.end(who, now, Verdict::Wrong), None);
    assert_eq!(limits.count(who), 1);
}

#[test]
fn one_address_runs_one_attempt_at_a_time() {
    let mut limits = Limits::default();
    let who = ip("26.1.2.3");
    let now = Instant::now();
    assert_eq!(limits.begin(who, now), Ok(()));
    assert_eq!(limits.begin(who, now), Err(Refusal::Busy));
    assert_eq!(limits.begin(ip("26.1.2.4"), now), Ok(()));
    limits.end(who, now, Verdict::Wrong);
    assert_eq!(limits.begin(who, now), Ok(()));
}

#[test]
fn many_addresses_together_hit_the_shared_cap() {
    let mut limits = Limits::default();
    let mut now = Instant::now();
    for i in 0..GLOBAL_FAILS {
        let who = IpAddr::from([10, 0, (i / 250) as u8, (i % 250) as u8 + 1]);
        assert_eq!(limits.begin(who, now), Ok(()), "pokus {i}");
        limits.end(who, now, Verdict::Wrong);
    }
    let fresh = ip("10.9.9.9");
    assert!(matches!(limits.begin(fresh, now), Err(Refusal::Locked(_))));
    now += GLOBAL_WINDOW;
    assert_eq!(limits.begin(fresh, now), Ok(()));
}

// --- sezeni -------------------------------------------------------------------------------------------

#[test]
fn a_session_lives_while_it_is_used_and_expires_when_idle() {
    let mut sessions = Sessions::default();
    let mut now = Instant::now();
    sessions.open("a".into(), "HDTEST".into(), now);
    now += SESSION_IDLE - Duration::from_secs(1);
    assert_eq!(sessions.user("a", now).as_deref(), Some("HDTEST"));
    // Dotaz sezeni prodlouzil.
    now += SESSION_IDLE - Duration::from_secs(1);
    assert_eq!(sessions.user("a", now).as_deref(), Some("HDTEST"));
    now += SESSION_IDLE;
    assert_eq!(sessions.user("a", now), None);
    assert!(sessions.map.is_empty());
    assert_eq!(sessions.user("neznamy", now), None);
}

#[test]
fn a_running_game_connection_keeps_the_session_alive() {
    let mut sessions = Sessions::default();
    let mut now = Instant::now();
    sessions.open("a".into(), "HDTEST".into(), now);
    assert!(sessions.hold("a", now));
    now += SESSION_IDLE * 3;
    assert_eq!(sessions.user("a", now).as_deref(), Some("HDTEST"));
    sessions.release("a", now);
    now += SESSION_IDLE;
    assert_eq!(sessions.user("a", now), None);
    assert!(!sessions.hold("a", now));
}

#[test]
fn a_session_has_a_limited_number_of_game_connections() {
    let mut sessions = Sessions::default();
    let now = Instant::now();
    sessions.open("a".into(), "HDTEST".into(), now);
    for _ in 0..MAX_LIVE {
        assert!(sessions.hold("a", now));
    }
    assert!(!sessions.hold("a", now));
    sessions.release("a", now);
    assert!(sessions.hold("a", now));
}

#[test]
fn a_full_table_drops_the_longest_idle_session_first() {
    let mut sessions = Sessions::default();
    let start = Instant::now();
    for i in 0..MAX_SESSIONS {
        let token: Arc<str> = format!("t{i}").into();
        sessions.open(token, "X".into(), start + Duration::from_secs(i as u64));
    }
    // Nejstarsi sezeni hraje, druhe nejstarsi je necinne.
    assert!(sessions.hold("t0", start));
    let now = start + Duration::from_secs(MAX_SESSIONS as u64);
    sessions.open("novy".into(), "Y".into(), now);
    assert_eq!(sessions.map.len(), MAX_SESSIONS);
    assert!(sessions.map.contains_key("t0"));
    assert!(!sessions.map.contains_key("t1"));
    assert!(sessions.map.contains_key("novy"));
}

// --- hlavicky ---------------------------------------------------------------------------------------

#[test]
fn a_cookie_is_found_among_others() {
    let mut headers = HeaderMap::new();
    headers.append(header::COOKIE, "a=1; hd_sezeni=abc ; b=2".parse().unwrap());
    headers.append(header::COOKIE, "c=3".parse().unwrap());
    assert_eq!(cookie(&headers, "hd_sezeni"), Some("abc"));
    assert_eq!(cookie(&headers, "c"), Some("3"));
    assert_eq!(cookie(&headers, "sezeni"), None);
    assert_eq!(cookie(&HeaderMap::new(), "hd_sezeni"), None);
}

#[test]
fn the_origin_must_be_this_server() {
    let host = Some("26.1.2.3:8443");
    assert!(origin_ok(Some("https://26.1.2.3:8443"), host, true));
    assert!(origin_ok(None, host, false));
    assert!(!origin_ok(None, host, true));
    assert!(!origin_ok(Some("https://evil.example"), host, false));
    assert!(!origin_ok(Some("https://26.1.2.3:9000"), host, false));
    assert!(!origin_ok(Some("null"), host, false));
    assert!(!origin_ok(Some("ftp://26.1.2.3:8443"), host, false));
    assert!(!origin_ok(Some("https://26.1.2.3:8443"), None, false));
    assert!(origin_ok(
        Some("http://LocalHost:8090"),
        Some("localhost:8090"),
        true
    ));
}

#[test]
fn only_this_computer_is_a_local_host() {
    for local in [
        "127.0.0.1:8090",
        "127.0.0.1",
        "localhost:8090",
        "LOCALHOST",
        "[::1]:8090",
        "[::1]",
        "127.1.2.3:1",
    ] {
        assert!(host_is_local(local), "{local}");
    }
    for other in [
        "evil.example:8090",
        "192.168.1.20:8090",
        "26.1.2.3",
        "localhost.evil.example",
        "",
        "[fe80::1]:8090",
    ] {
        assert!(!host_is_local(other), "{other}");
    }
}

#[test]
fn credentials_must_fit_the_game() {
    assert!(valid_credential("hdtest"));
    assert!(valid_credential("a b!@#"));
    assert!(valid_credential("1234567890123456"));
    assert!(!valid_credential(""));
    assert!(!valid_credential("12345678901234567"));
    assert!(!valid_credential("hd\ntest"));
    assert!(!valid_credential("hdtést"));
    assert_eq!(
        credentials(br#"{"user":" hdtest ","pass":" tajne "}"#),
        Some(("hdtest".into(), " tajne ".into()))
    );
    assert_eq!(credentials(br#"{"user":"hdtest"}"#), None);
    assert_eq!(credentials(br#"{"user":1,"pass":"x"}"#), None);
    assert_eq!(credentials(b"user=hdtest&pass=x"), None);
}

// --- brana a `/api` pres smerovac ---------------------------------------------------------------

/// Server s jednou chranenou adresou a s falesnym overenim: heslo `tajne` plati, `server` znamena
/// nedostupny prihlasovaci server, cokoli jineho je spatne.
fn app(enabled: bool, secure: bool) -> Router {
    let verify: Verifier = Arc::new(|_user, pass| match pass {
        "tajne" => Verdict::Ok,
        "server" => Verdict::Unavailable,
        _ => Verdict::Wrong,
    });
    let auth = Auth::new(enabled, secure, verify);
    Router::new()
        .route("/data/soubor", get(|| async { "data hry" }))
        .route("/ws/8085", get(|| async { "most" }))
        .merge(router(Arc::clone(&auth)))
        .fallback(|| async { "stranka" })
        .layer(axum::middleware::from_fn_with_state(auth, gate))
}

const HOST: &str = "26.1.2.3:8443";

fn request(method: &str, path: &str, from: &str) -> axum::http::request::Builder {
    let peer: SocketAddr = format!("{from}:50000").parse().unwrap();
    HttpRequest::builder()
        .method(method)
        .uri(path)
        .header(header::HOST, HOST)
        .extension(ConnectInfo(ClientAddr(peer)))
}

async fn send(app: &Router, request: HttpRequest<Body>) -> (StatusCode, HeaderMap, String) {
    let response = app.clone().oneshot(request).await.unwrap();
    let (parts, body) = response.into_parts();
    let bytes = axum::body::to_bytes(body, 1 << 20).await.unwrap();
    (
        parts.status,
        parts.headers,
        String::from_utf8_lossy(&bytes).into_owned(),
    )
}

async fn get_path(app: &Router, path: &str, cookie: Option<&str>) -> (StatusCode, String) {
    let mut builder = request("GET", path, "26.1.2.3");
    if let Some(cookie) = cookie {
        builder = builder.header(header::COOKIE, cookie);
    }
    let (status, _, body) = send(app, builder.body(Body::empty()).unwrap()).await;
    (status, body)
}

async fn post_login(
    app: &Router,
    from: &str,
    user: &str,
    pass: &str,
) -> (StatusCode, HeaderMap, String) {
    let body = serde_json::json!({ "user": user, "pass": pass }).to_string();
    let request = request("POST", "/api/login", from)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::ORIGIN, format!("https://{HOST}"))
        .body(Body::from(body))
        .unwrap();
    send(app, request).await
}

/// `jmeno=hodnota` z hlavicky `Set-Cookie`.
fn session_cookie(headers: &HeaderMap) -> String {
    let set = headers.get(header::SET_COOKIE).unwrap().to_str().unwrap();
    set.split(';').next().unwrap().to_owned()
}

#[tokio::test]
async fn without_a_session_only_the_login_page_and_its_api_answer() {
    let app = app(true, true);
    for open in ["/", "/index.html", "/api/session"] {
        assert_eq!(get_path(&app, open, None).await.0, StatusCode::OK, "{open}");
    }
    for closed in [
        "/data/soubor",
        "/benilla_web.js",
        "/benilla_web_bg.wasm",
        "/hd/assets/x",
        "/index.html/",
        "//",
        "/api/neco",
    ] {
        assert_eq!(
            get_path(&app, closed, None).await.0,
            StatusCode::UNAUTHORIZED,
            "{closed}"
        );
    }
    let bogus = format!("__Host-hd_sezeni={}", "0".repeat(64));
    assert_eq!(
        get_path(&app, "/data/soubor", Some(&bogus)).await.0,
        StatusCode::UNAUTHORIZED
    );
    let (_, body) = get_path(&app, "/api/session", None).await;
    assert_eq!(body, r#"{"auth":true,"dev":false,"registrace":false,"user":null}"#);
}

#[tokio::test]
async fn a_login_opens_the_data_and_a_logout_closes_it_again() {
    let app = app(true, true);
    let (status, headers, body) = post_login(&app, "26.1.2.3", "hdtest", "tajne").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, r#"{"ok":true,"user":"HDTEST"}"#);
    let set = headers.get(header::SET_COOKIE).unwrap().to_str().unwrap();
    assert!(set.starts_with("__Host-hd_sezeni="), "{set}");
    for attribute in ["Path=/", "HttpOnly", "SameSite=Strict", "Secure"] {
        assert!(set.contains(attribute), "{set}");
    }
    assert!(!set.contains("tajne"));
    let cookie = session_cookie(&headers);

    assert_eq!(
        get_path(&app, "/data/soubor", Some(&cookie)).await,
        (StatusCode::OK, "data hry".into())
    );
    assert_eq!(
        get_path(&app, "/benilla_web.js", Some(&cookie)).await,
        (StatusCode::OK, "stranka".into())
    );
    let (_, body) = get_path(&app, "/api/session", Some(&cookie)).await;
    assert_eq!(body, r#"{"auth":true,"dev":false,"registrace":false,"user":"HDTEST"}"#);

    let logout = request("POST", "/api/logout", "26.1.2.3")
        .header(header::COOKIE, &cookie)
        .header(header::ORIGIN, format!("https://{HOST}"))
        .body(Body::empty())
        .unwrap();
    let (status, headers, _) = send(&app, logout).await;
    assert_eq!(status, StatusCode::OK);
    let cleared = headers.get(header::SET_COOKIE).unwrap().to_str().unwrap();
    assert!(cleared.contains("Max-Age=0"), "{cleared}");
    assert_eq!(
        get_path(&app, "/data/soubor", Some(&cookie)).await.0,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn a_new_login_replaces_the_session_it_came_with() {
    let app = app(true, false);
    let (_, headers, _) = post_login(&app, "26.1.2.3", "hdtest", "tajne").await;
    let first = session_cookie(&headers);
    assert!(first.starts_with("hd_sezeni="), "{first}");
    let set = headers.get(header::SET_COOKIE).unwrap().to_str().unwrap();
    assert!(!set.contains("Secure"), "{set}");

    let body = serde_json::json!({ "user": "lolo", "pass": "tajne" }).to_string();
    let again = request("POST", "/api/login", "26.1.2.3")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, &first)
        .body(Body::from(body))
        .unwrap();
    let (status, headers, _) = send(&app, again).await;
    assert_eq!(status, StatusCode::OK);
    let second = session_cookie(&headers);
    assert_ne!(first, second);
    assert_eq!(
        get_path(&app, "/data/soubor", Some(&first)).await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        get_path(&app, "/data/soubor", Some(&second)).await.0,
        StatusCode::OK
    );
}

#[tokio::test]
async fn wrong_passwords_lock_the_address_even_for_the_right_one() {
    let app = app(true, true);
    for attempt in 1..=LOCK_EVERY {
        let (status, headers, body) = post_login(&app, "26.1.2.3", "hdtest", "spatne").await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "pokus {attempt}");
        assert!(headers.get(header::SET_COOKIE).is_none());
        assert!(body.contains(r#""error":"credentials""#), "{body}");
    }
    let (status, headers, body) = post_login(&app, "26.1.2.3", "hdtest", "tajne").await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    assert!(headers.get(header::RETRY_AFTER).is_some());
    assert!(headers.get(header::SET_COOKIE).is_none());
    assert!(body.contains(r#""error":"locked""#), "{body}");
    // Jina adresa zamcena neni.
    assert_eq!(
        post_login(&app, "26.1.2.4", "hdtest", "tajne").await.0,
        StatusCode::OK
    );
}

#[tokio::test]
async fn a_dead_login_server_is_not_a_wrong_password() {
    let app = app(true, true);
    for _ in 0..LOCK_EVERY + 2 {
        let (status, _, body) = post_login(&app, "26.1.2.3", "hdtest", "server").await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert!(body.contains(r#""error":"server""#), "{body}");
    }
    assert_eq!(
        post_login(&app, "26.1.2.3", "hdtest", "tajne").await.0,
        StatusCode::OK
    );
}

#[tokio::test]
async fn a_login_must_be_json_from_this_page_with_credentials_the_game_could_know() {
    let app = app(true, true);
    let form = request("POST", "/api/login", "26.1.2.3")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from("user=hdtest&pass=tajne"))
        .unwrap();
    assert_eq!(send(&app, form).await.0, StatusCode::UNSUPPORTED_MEDIA_TYPE);

    let foreign = request("POST", "/api/login", "26.1.2.3")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::ORIGIN, "https://evil.example")
        .body(Body::from(r#"{"user":"hdtest","pass":"tajne"}"#))
        .unwrap();
    assert_eq!(send(&app, foreign).await.0, StatusCode::FORBIDDEN);

    let broken = request("POST", "/api/login", "26.1.2.3")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from("{"))
        .unwrap();
    assert_eq!(send(&app, broken).await.0, StatusCode::BAD_REQUEST);

    let huge = request("POST", "/api/login", "26.1.2.3")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(format!(
            r#"{{"user":"hdtest","pass":"{}"}}"#,
            "x".repeat(4000)
        )))
        .unwrap();
    assert_eq!(send(&app, huge).await.0, StatusCode::PAYLOAD_TOO_LARGE);

    // Prilis dlouhe heslo hra mit nemuze: odmitne se a jako spatny pokus se nepocita.
    for _ in 0..LOCK_EVERY + 2 {
        let (status, _, _) = post_login(&app, "26.1.2.3", "hdtest", "12345678901234567").await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }
    assert_eq!(
        post_login(&app, "26.1.2.3", "hdtest", "tajne").await.0,
        StatusCode::OK
    );
    assert_eq!(
        get_path(&app, "/api/login", None).await.0,
        StatusCode::METHOD_NOT_ALLOWED
    );
}

#[tokio::test]
async fn the_game_bridge_needs_a_session_and_this_page_as_origin() {
    let app = app(true, true);
    let (_, headers, _) = post_login(&app, "26.1.2.3", "hdtest", "tajne").await;
    let cookie = session_cookie(&headers);
    let bridge = |origin: Option<&str>, cookie: Option<&str>| {
        let mut builder = request("GET", "/ws/8085", "26.1.2.3");
        if let Some(origin) = origin {
            builder = builder.header(header::ORIGIN, origin);
        }
        if let Some(cookie) = cookie {
            builder = builder.header(header::COOKIE, cookie);
        }
        builder.body(Body::empty()).unwrap()
    };
    let ours = format!("https://{HOST}");
    assert_eq!(
        send(&app, bridge(Some(&ours), Some(&cookie))).await.0,
        StatusCode::OK
    );
    assert_eq!(
        send(&app, bridge(Some(&ours), None)).await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        send(&app, bridge(None, Some(&cookie))).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        send(&app, bridge(Some("https://evil.example"), Some(&cookie)))
            .await
            .0,
        StatusCode::FORBIDDEN
    );
}

#[tokio::test]
async fn without_auth_the_server_answers_only_as_this_computer() {
    let app = app(false, false);
    let local = |host: &str, path: &str| {
        HttpRequest::builder()
            .uri(path)
            .header(header::HOST, host)
            .body(Body::empty())
            .unwrap()
    };
    let (status, _, body) = send(&app, local("127.0.0.1:8090", "/data/soubor")).await;
    assert_eq!((status, body.as_str()), (StatusCode::OK, "data hry"));
    assert_eq!(
        send(&app, local("localhost:8090", "/data/soubor")).await.0,
        StatusCode::OK
    );
    let (_, _, body) = send(&app, local("127.0.0.1:8090", "/api/session")).await;
    assert_eq!(body, r#"{"auth":false,"dev":true,"registrace":false,"user":null}"#);
    // Jmeno, ktere se jen preklada na 127.0.0.1, data nedostane.
    assert_eq!(
        send(&app, local("evil.example:8090", "/data/soubor"))
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        send(&app, local("evil.example:8090", "/")).await.0,
        StatusCode::FORBIDDEN
    );
    let no_host = HttpRequest::builder().uri("/").body(Body::empty()).unwrap();
    assert_eq!(send(&app, no_host).await.0, StatusCode::FORBIDDEN);
    // Prihlaseni tu neni.
    let peer: SocketAddr = "127.0.0.1:50000".parse().unwrap();
    let login = HttpRequest::builder()
        .method("POST")
        .uri("/api/login")
        .header(header::HOST, "127.0.0.1:8090")
        .header(header::CONTENT_TYPE, "application/json")
        .extension(ConnectInfo(ClientAddr(peer)))
        .body(Body::from(r#"{"user":"hdtest","pass":"tajne"}"#))
        .unwrap();
    assert_eq!(send(&app, login).await.0, StatusCode::NOT_FOUND);
    // Most do hry chce i tady stranku tohoto serveru.
    let bridge = HttpRequest::builder()
        .uri("/ws/8085")
        .header(header::HOST, "127.0.0.1:8090")
        .header(header::ORIGIN, "http://evil.example")
        .body(Body::empty())
        .unwrap();
    assert_eq!(send(&app, bridge).await.0, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn a_held_session_survives_and_tokens_are_long_and_distinct() {
    let auth = Auth::new(true, true, Arc::new(|_, _| Verdict::Ok));
    let a = auth.new_token().unwrap();
    let b = auth.new_token().unwrap();
    assert_eq!(a.len(), 64);
    assert_ne!(a, b);
    auth.lock()
        .sessions
        .open(Arc::clone(&a), "HDTEST".into(), Instant::now());
    let granted = Granted {
        token: Arc::clone(&a),
    };
    let hold = auth.hold(&granted).unwrap();
    assert_eq!(auth.lock().sessions.map[&a].live, 1);
    drop(hold);
    assert_eq!(auth.lock().sessions.map[&a].live, 0);
    let stranger = Granted {
        token: Arc::clone(&b),
    };
    assert!(auth.hold(&stranger).is_none());
}
