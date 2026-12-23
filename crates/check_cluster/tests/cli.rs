//! End-to-end tests against a small fake Icinga API (plain HTTP on localhost).

#![allow(clippy::unwrap_used)] // test helpers may panic

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::process::Command;
use std::sync::mpsc;
use std::thread;

/// A request as seen by the fake server.
#[derive(Debug)]
struct Seen {
    request_line: String,
    headers: Vec<String>,
    body: String,
}

/// Serves exactly one request with `status` and `body`, returns the URL and the request.
fn fake_api(status: &'static str, body: &'static str) -> (String, mpsc::Receiver<Seen>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut request_line = String::new();
        reader.read_line(&mut request_line).unwrap();
        let mut headers = Vec::new();
        let mut len = 0;
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            let line = line.trim_end().to_owned();
            if line.is_empty() {
                break;
            }
            if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                len = v.trim().parse().unwrap();
            }
            headers.push(line);
        }
        let mut buf = vec![0; len];
        reader.read_exact(&mut buf).unwrap();
        let mut stream = stream;
        write!(
            stream,
            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        tx.send(Seen {
            request_line: request_line.trim_end().to_owned(),
            headers,
            body: String::from_utf8(buf).unwrap(),
        })
        .unwrap();
    });
    (url, rx)
}

fn run(url: &str, extra: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_check_cluster"))
        .args([
            "--api-url",
            url,
            "--api-user",
            "monitor",
            "-s",
            "apache2",
            "-t",
            "5s",
            "--allow-http",
        ])
        .args(extra)
        .env("ICINGA_API_PASSWORD", "s3cret")
        .output()
        .unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
    )
}

const TWO_OF_THREE: &str = r#"{"results":[
 {"name":"web1!apache2","attrs":{"host_name":"web1","name":"apache2","last_hard_state":0.0,"downtime_depth":0.0,"acknowledgement":0.0,"last_check_result":{"output":"HTTP OK","state":0.0}}},
 {"name":"web2!apache2","attrs":{"host_name":"web2","name":"apache2","last_hard_state":2.0,"downtime_depth":0.0,"acknowledgement":1.0,"last_check_result":{"output":"connection refused","state":2.0}}},
 {"name":"web3!apache2","attrs":{"host_name":"web3","name":"apache2","last_hard_state":0.0,"downtime_depth":0.0,"acknowledgement":0.0,"last_check_result":{"output":"HTTP OK","state":0.0}}}
]}"#;

#[test]
fn request_and_evaluation() {
    let (url, seen) = fake_api("200 OK", TWO_OF_THREE);
    let (code, out) = run(
        &url,
        &["-H", "web1,web2", "-H", "web3", "-w", "3:", "-c", "2:"],
    );
    assert_eq!(code, 1, "{out}");
    assert!(
        out.starts_with("WARNING - 2 of 3 'apache2' services OK (1 critical) | 'ok'=2;3:;2:;0;3"),
        "{out}"
    );
    assert!(
        out.contains("[CRITICAL] web2!apache2 (acknowledged): connection refused"),
        "{out}"
    );

    let req = seen.recv().unwrap();
    assert_eq!(req.request_line, "POST /v1/objects/services HTTP/1.1");
    let has = |h: &str| req.headers.iter().any(|x| x.eq_ignore_ascii_case(h));
    assert!(has("x-http-method-override: GET"), "{:?}", req.headers);
    // base64("monitor:s3cret")
    assert!(
        has("authorization: Basic bW9uaXRvcjpzM2NyZXQ="),
        "{:?}",
        req.headers
    );
    let body: serde_json::Value = serde_json::from_str(&req.body).unwrap();
    assert_eq!(body["filter"], "service.name == svc && host.name in hosts");
    assert_eq!(
        body["filter_vars"]["hosts"],
        serde_json::json!(["web1", "web2", "web3"])
    );
}

#[test]
fn hostgroup_query() {
    let (url, seen) = fake_api("200 OK", TWO_OF_THREE);
    let (code, _) = run(&url, &["-g", "webservers"]);
    assert_eq!(code, 0);
    let body: serde_json::Value = serde_json::from_str(&seen.recv().unwrap().body).unwrap();
    assert_eq!(body["filter"], "service.name == svc && hg in host.groups");
    assert_eq!(body["filter_vars"]["hg"], "webservers");
}

#[test]
fn nothing_found_is_unknown() {
    let (url, _seen) = fake_api("200 OK", r#"{"results":[]}"#);
    let (code, out) = run(&url, &["-H", "web9"]);
    assert_eq!(code, 3, "{out}");
    assert!(
        out.starts_with("UNKNOWN - no service 'apache2' found on web9"),
        "{out}"
    );
}

#[test]
fn auth_failure_is_unknown() {
    let (url, _seen) = fake_api(
        "401 Unauthorized",
        r#"{"error":401,"status":"Unauthorized"}"#,
    );
    let (code, out) = run(&url, &["-H", "web1"]);
    assert_eq!(code, 3, "{out}");
    assert!(
        out.contains("authentication failed for user 'monitor'"),
        "{out}"
    );
}

#[test]
fn unreachable_api_is_unknown() {
    // bind and drop to get a port that is very likely closed
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let (code, out) = run(&format!("http://127.0.0.1:{port}"), &["-H", "web1"]);
    assert_eq!(code, 3, "{out}");
    assert!(out.starts_with("UNKNOWN - Icinga API request to"), "{out}");
}

/// Runs the check without `--allow-http` and without a password in the environment.
fn run_plain(args: &[&str], password: Option<&str>) -> (i32, String) {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_check_cluster"));
    cmd.args(["--api-user", "monitor", "-s", "apache2", "-H", "web1"])
        .args(args)
        .env_remove("ICINGA_API_PASSWORD");
    if let Some(p) = password {
        cmd.env("ICINGA_API_PASSWORD", p);
    }
    let out = cmd.output().unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
    )
}

#[test]
fn http_is_rejected_and_nothing_is_sent() {
    let (url, seen) = fake_api("200 OK", TWO_OF_THREE);
    let (code, out) = run_plain(&["--api-url", &url], Some("s3cret"));
    assert_eq!(code, 3, "{out}");
    assert!(out.contains("would send the password unencrypted"), "{out}");
    assert!(!out.contains("s3cret"), "{out}");
    assert!(seen.try_recv().is_err(), "no request may be sent");
}

#[test]
fn redirects_are_not_followed() {
    let (url, _seen) = fake_api("302 Found\r\nLocation: http://127.0.0.1:1/", "{}");
    let (code, out) = run(&url, &["-H", "web1"]);
    assert_eq!(code, 3, "{out}");
    assert!(out.contains("HTTP 302"), "{out}");
}

#[test]
fn password_file() {
    let file = std::env::temp_dir().join(format!("omni-pw-{}", std::process::id()));
    std::fs::write(&file, "s3cret\r\ncomment\n").unwrap();
    let path = file.to_str().unwrap();
    let (url, seen) = fake_api("200 OK", TWO_OF_THREE);
    let base = ["--allow-http", "--api-url", &url, "--api-password-file"];
    let (code, out) = run_plain(&[&base[..], &[path]].concat(), Some("other"));
    assert_eq!(code, 0, "{out}");
    let headers = seen.recv().unwrap().headers;
    assert!(
        headers
            .iter()
            .any(|h| h.eq_ignore_ascii_case("authorization: Basic bW9uaXRvcjpzM2NyZXQ=")),
        "{headers:?}"
    );

    std::fs::write(&file, "\n").unwrap();
    let (code, out) = run_plain(&[&base[..], &[path]].concat(), None);
    assert!(code == 3 && out.contains("empty first line"), "{out}");
    std::fs::remove_file(&file).unwrap();
    let (code, out) = run_plain(&[&base[..], &[path]].concat(), None);
    assert!(code == 3 && out.contains("cannot read"), "{out}");

    let (code, out) = run_plain(&["--api-url", "https://127.0.0.1:1"], None);
    assert!(code == 3 && out.contains("no API password"), "{out}");
}

#[test]
fn missing_members_is_usage_error() {
    let (code, out) = run("http://127.0.0.1:1", &[]);
    assert_eq!(code, 3, "{out}");
}
