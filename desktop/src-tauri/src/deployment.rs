//! The Dotnote deployment this window opens.
//!
//! Each person runs Dotnote in their own Cloudflare account, so the desktop
//! shell does not ship a notes server. It stores one URL and loads that
//! deployment the same way a browser tab would: same origin, session cookie,
//! IndexedDB. The setup page is the only local UI.

use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use url::Url;

pub const APP_IDENTIFIER: &str = "cloud.dotnote.desktop";

#[derive(Debug, Clone, Serialize, Deserialize)]
struct StoredDeployment {
    url: String,
}

#[derive(Default)]
pub struct SetupNotice(pub Mutex<Option<String>>);

pub fn app_data_dir() -> Result<PathBuf, String> {
    let base = dirs::data_dir().ok_or_else(|| "Could not resolve app data directory".to_string())?;
    Ok(base.join(APP_IDENTIFIER))
}

fn deployment_path() -> Result<PathBuf, String> {
    Ok(app_data_dir()?.join("deployment.json"))
}

pub fn load_saved_url() -> Option<Url> {
    let raw = fs::read_to_string(deployment_path().ok()?).ok()?;
    let raw = raw.trim_start_matches('\u{feff}');
    let stored: StoredDeployment = serde_json::from_str(raw).ok()?;
    parse_deployment_url(&stored.url).ok()
}

pub fn save_url(url: &Url) -> Result<(), String> {
    let dir = app_data_dir()?;
    fs::create_dir_all(&dir).map_err(|e| format!("create data dir: {e}"))?;
    let stored = StoredDeployment {
        url: url.as_str().trim_end_matches('/').to_string(),
    };
    let json = serde_json::to_string_pretty(&stored).map_err(|e| e.to_string())? + "\n";
    fs::write(deployment_path()?, json).map_err(|e| e.to_string())
}

/// Accept a pasted deployment address. Adds https when the scheme is missing.
pub fn parse_deployment_url(input: &str) -> Result<Url, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("Enter your Dotnote URL.".into());
    }
    let with_scheme = if trimmed.contains("://") {
        trimmed.to_string()
    } else {
        format!("https://{trimmed}")
    };
    let mut url = Url::parse(&with_scheme).map_err(|_| "That is not a valid URL.".to_string())?;
    match url.scheme() {
        "https" => {}
        "http" if is_local_host(url.host_str()) => {}
        "http" => return Err("Use https, or http only for localhost.".into()),
        _ => return Err("Use an http or https Dotnote URL.".into()),
    }
    if url.host_str().is_none() {
        return Err("That URL is missing a host.".into());
    }
    url.set_fragment(None);
    if url.path() == "/" {
        url.set_path("");
    }
    Ok(url)
}

fn is_local_host(host: Option<&str>) -> bool {
    matches!(host, Some("localhost" | "127.0.0.1" | "::1"))
}

pub fn is_local_app_url(url: &Url) -> bool {
    if url.scheme() == "tauri" {
        return true;
    }
    matches!(url.scheme(), "asset" | "ipc" | "http" | "https")
        && matches!(
            url.host_str(),
            Some("tauri.localhost" | "asset.localhost" | "ipc.localhost")
        )
}

pub fn is_same_deployment(url: &Url, deployment: &Url) -> bool {
    url.origin() == deployment.origin()
}

pub fn is_external_http(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https" | "mailto")
}

/// Confirm the address is a Dotnote Worker before the window navigates there.
pub fn probe_deployment(url: &Url) -> Result<(), String> {
    let health = url
        .join("/api/health")
        .map_err(|_| "Could not build the health URL.".to_string())?;
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(12))
        .redirect(reqwest::redirect::Policy::limited(5))
        .build()
        .map_err(|e| format!("http client: {e}"))?;
    let response = client
        .get(health)
        .header("Accept", "application/json")
        .send()
        .map_err(|e| format!("Could not reach that URL: {e}"))?;
    if !response.status().is_success() {
        return Err(format!(
            "That URL answered {}, not a Dotnote health check.",
            response.status()
        ));
    }
    let body: serde_json::Value = response
        .json()
        .map_err(|_| "That URL did not return Dotnote health JSON.".to_string())?;
    if body.get("ok") == Some(&serde_json::Value::Bool(true))
        && body.get("service").and_then(|v| v.as_str()) == Some("dotnote")
    {
        Ok(())
    } else {
        Err("That URL is reachable, but it is not a Dotnote deployment.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_https_and_strips_slash() {
        let url = parse_deployment_url("demo.dotnote.cloud/").unwrap();
        assert_eq!(url.as_str(), "https://demo.dotnote.cloud/");
        assert_eq!(url.origin().ascii_serialization(), "https://demo.dotnote.cloud");
    }

    #[test]
    fn keeps_localhost_http() {
        let url = parse_deployment_url("http://127.0.0.1:8787").unwrap();
        assert_eq!(url.scheme(), "http");
    }

    #[test]
    fn rejects_remote_http() {
        assert!(parse_deployment_url("http://example.com").is_err());
    }
}
