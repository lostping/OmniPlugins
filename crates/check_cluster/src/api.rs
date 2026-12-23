//! Querying service states from the Icinga2 REST API.

use std::time::Duration;

use anyhow::{Context, bail};
use base64::Engine;
use serde::Deserialize;
use serde_json::{Value, json};
use ureq::tls::{PemItem, RootCerts, TlsConfig};

/// Connection settings.
#[derive(Debug)]
pub struct Connection<'a> {
    /// Base URL, e.g. `https://icinga-master.example.com:5665`.
    pub url: &'a str,
    pub user: &'a str,
    pub password: &'a str,
    /// PEM file with the CA that signed the API certificate (usually the Icinga CA).
    pub ca: Option<&'a str>,
    pub insecure: bool,
    /// Permit `http://`, which sends the password unencrypted.
    pub allow_http: bool,
    pub timeout: Duration,
}

/// Which services to fetch.
#[derive(Debug)]
pub enum Selection<'a> {
    Hosts {
        service: &'a str,
        hosts: &'a [String],
    },
    HostGroup {
        service: &'a str,
        group: &'a str,
    },
}

impl Selection<'_> {
    /// Request body. Names are passed as `filter_vars`, never inserted into the filter text,
    /// so no quoting is needed and names cannot change the filter.
    pub fn body(&self) -> Value {
        let attrs = [
            "host_name",
            "name",
            "display_name",
            "last_hard_state",
            "downtime_depth",
            "acknowledgement",
            "last_check_result",
        ];
        match self {
            Selection::Hosts { service, hosts } => json!({
                "filter": "service.name == svc && host.name in hosts",
                "filter_vars": { "svc": service, "hosts": hosts },
                "attrs": attrs,
            }),
            Selection::HostGroup { service, group } => json!({
                "filter": "service.name == svc && hg in host.groups",
                "filter_vars": { "svc": service, "hg": group },
                "attrs": attrs,
            }),
        }
    }
}

/// One service object as returned by the API.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Service {
    pub host_name: String,
    pub name: String,
    #[serde(default)]
    pub display_name: String,
    /// 0 OK, 1 WARNING, 2 CRITICAL, 3 UNKNOWN.
    #[serde(default)]
    pub last_hard_state: f64,
    #[serde(default)]
    pub downtime_depth: f64,
    /// 0 none, 1 normal, 2 sticky.
    #[serde(default)]
    pub acknowledgement: f64,
    /// `None` while the service has never been checked (pending).
    #[serde(default)]
    pub last_check_result: Option<CheckResult>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct CheckResult {
    #[serde(default)]
    pub output: String,
}

#[derive(Deserialize)]
struct Response {
    results: Vec<Object>,
}

#[derive(Deserialize)]
struct Object {
    attrs: Service,
}

fn agent(conn: &Connection<'_>) -> anyhow::Result<ureq::Agent> {
    let roots = match conn.ca {
        None => RootCerts::PlatformVerifier,
        Some(path) => {
            let pem = std::fs::read(path).with_context(|| format!("cannot read --ca '{path}'"))?;
            let certs: Vec<_> = ureq::tls::parse_pem(&pem)
                .filter_map(|item| match item {
                    Ok(PemItem::Certificate(c)) => Some(c),
                    _ => None,
                })
                .collect();
            if certs.is_empty() {
                bail!("--ca '{path}' contains no PEM certificate");
            }
            RootCerts::new_with_certs(&certs)
        }
    };
    let tls = TlsConfig::builder()
        .root_certs(roots)
        .disable_verification(conn.insecure)
        .build();
    let config = ureq::Agent::config_builder()
        .tls_config(tls)
        .timeout_global(Some(conn.timeout))
        .https_only(!conn.allow_http)
        // the API never redirects; following one could leave the verified server
        .max_redirects(0)
        .http_status_as_error(false)
        .build();
    Ok(ureq::Agent::new_with_config(config))
}

/// Rejects URLs that would send the password unencrypted.
fn check_scheme(url: &str, allow_http: bool) -> anyhow::Result<()> {
    let scheme = url.split_once("://").map(|(s, _)| s.to_ascii_lowercase());
    match scheme.as_deref() {
        Some("https") => Ok(()),
        Some("http") if allow_http => Ok(()),
        Some("http") => bail!(
            "--api-url '{url}' would send the password unencrypted; use https:// \
             (or --allow-http for tests)"
        ),
        _ => bail!("invalid --api-url '{url}': must start with https://"),
    }
}

/// Fetches the selected services.
pub fn fetch(conn: &Connection<'_>, sel: &Selection<'_>) -> anyhow::Result<Vec<Service>> {
    check_scheme(conn.url, conn.allow_http)?;
    let url = format!("{}/v1/objects/services", conn.url.trim_end_matches('/'));
    let auth = base64::engine::general_purpose::STANDARD
        .encode(format!("{}:{}", conn.user, conn.password));
    let mut resp = agent(conn)?
        .post(&url)
        .header("Accept", "application/json")
        .header("Authorization", format!("Basic {auth}"))
        // the API takes the query in the body; POST with this header means GET
        .header("X-HTTP-Method-Override", "GET")
        .send_json(sel.body())
        .with_context(|| format!("Icinga API request to {url} failed"))?;

    let status = resp.status().as_u16();
    let text = resp
        .body_mut()
        .read_to_string()
        .context("cannot read Icinga API response")?;
    match status {
        200 => {}
        401 => bail!("Icinga API: authentication failed for user '{}'", conn.user),
        403 => bail!(
            "Icinga API: user '{}' may not read services (permission objects/query/Service)",
            conn.user
        ),
        _ => bail!("Icinga API returned HTTP {status}: {}", api_error(&text)),
    }
    let parsed: Response =
        serde_json::from_str(&text).context("unexpected response from the Icinga API")?;
    Ok(parsed.results.into_iter().map(|o| o.attrs).collect())
}

/// Extracts the `status` text of an Icinga error response, else the start of the body.
fn api_error(body: &str) -> String {
    serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| v.get("status").and_then(Value::as_str).map(str::to_owned))
        .unwrap_or_else(|| body.chars().take(200).collect())
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::float_cmp,
        reason = "the values come from exact literals, so exact comparison is intended"
    )]
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn body_uses_filter_vars() {
        let hosts = vec!["web1".to_owned(), "it's \"odd\"".to_owned()];
        let b = Selection::Hosts {
            service: "apache",
            hosts: &hosts,
        }
        .body();
        assert_eq!(b["filter"], "service.name == svc && host.name in hosts");
        assert_eq!(b["filter_vars"]["svc"], "apache");
        assert_eq!(b["filter_vars"]["hosts"][1], "it's \"odd\"");
        let b = Selection::HostGroup {
            service: "apache",
            group: "web",
        }
        .body();
        assert_eq!(b["filter"], "service.name == svc && hg in host.groups");
        assert_eq!(b["filter_vars"]["hg"], "web");
        assert!(
            b["attrs"]
                .as_array()
                .unwrap()
                .contains(&json!("last_hard_state"))
        );
    }

    #[test]
    fn parse_response() {
        let text = r#"{"results":[{"name":"web1!apache","type":"Service","attrs":{
            "host_name":"web1","name":"apache","display_name":"Apache","last_hard_state":2.0,
            "downtime_depth":1.0,"acknowledgement":0.0,
            "last_check_result":{"output":"connection refused","state":2.0}}},
            {"name":"web2!apache","attrs":{"host_name":"web2","name":"apache","last_check_result":null}}]}"#;
        let r: Response = serde_json::from_str(text).unwrap();
        assert_eq!(r.results.len(), 2);
        assert_eq!(r.results[0].attrs.last_hard_state, 2.0);
        assert_eq!(
            r.results[0]
                .attrs
                .last_check_result
                .as_ref()
                .unwrap()
                .output,
            "connection refused"
        );
        assert!(r.results[1].attrs.last_check_result.is_none());
    }

    #[test]
    fn only_https_by_default() {
        assert!(check_scheme("https://icinga:5665", false).is_ok());
        assert!(check_scheme("HTTPS://icinga:5665", false).is_ok());
        assert!(check_scheme("http://icinga:5665", true).is_ok());
        for bad in [
            "http://icinga:5665",
            "HTTP://icinga:5665",
            "icinga:5665",
            "",
        ] {
            assert!(check_scheme(bad, false).is_err(), "should reject {bad:?}");
        }
        assert!(check_scheme("ftp://icinga", true).is_err());
    }

    #[test]
    fn error_text() {
        assert_eq!(
            api_error(r#"{"error":404,"status":"No objects found."}"#),
            "No objects found."
        );
        assert_eq!(
            api_error("<html>bad gateway</html>"),
            "<html>bad gateway</html>"
        );
    }
}
