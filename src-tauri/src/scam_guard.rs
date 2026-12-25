//! Motmaenbash scam/phishing database guard.
//!
//! The upstream database (github.com/miladnouri/motmaenbash-data)
//! is a set of SHA-256 hash groups, Safe-Browsing style:
//! `malicious-data.json` is `[flagged_urls, flagged_sms, flagged_apps]`
//! where each entry is `{hashes: [sha256(hex)], type, match, level}`.
//! For URLs only group 0 matters: `match` 1 = domain hash,
//! 2 = specific-URL hash. Checking mirrors the official Android
//! app (`UrlUtils.analyzeUrl` + `DatabaseHelper.isUrlFlagged`):
//! strip scheme/`www.`, lowercase, cut query/fragment, then
//! compare sha256(domain-last-2-labels) and sha256(cleaned-url).

use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::Mutex;

pub const DATA_URL: &str =
    "https://github.com/miladnouri/motmaenbash-data/raw/main/data/malicious-data.json";
pub const CACHE_FILE: &str = "motmaenbash-data.json";

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ThreatInfo {
    pub threat_type: i32,
    pub level: i32,
    pub is_domain_match: bool,
}

pub fn threat_type_name(threat_type: i32) -> &'static str {
    match threat_type {
        1 => "phishing",
        2 => "scam",
        3 => "ponzi",
        _ => "malicious",
    }
}

#[derive(Default)]
pub struct ScamGuardState {
    domain_hashes: HashMap<String, ThreatInfo>,
    url_hashes: HashMap<String, ThreatInfo>,
    pub cache_path: std::path::PathBuf,
}

impl ScamGuardState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn load_from_cache(path: &std::path::Path) -> Self {
        let mut state = Self::new();
        state.cache_path = path.to_path_buf();
        if let Ok(raw) = std::fs::read_to_string(path) {
            state.replace_from_json(&raw);
        }
        state
    }

    pub fn replace_from_json(&mut self, raw: &str) {
        let (domains, urls) = parse_flagged_urls(raw);
        self.domain_hashes = domains;
        self.url_hashes = urls;
    }

    pub fn entry_count(&self) -> usize {
        self.domain_hashes.len() + self.url_hashes.len()
    }

    /// Mirrors DatabaseHelper.isUrlFlagged.
    pub fn check_url(&self, url: &str) -> Option<ThreatInfo> {
        let normalized = normalize(url);
        let cleaned = remove_query_and_fragment(&normalized);
        let domain = extract_domain(&normalized);

        let domain_hash = sha256_hex(&domain);
        if let Some(info) = self.domain_hashes.get(&domain_hash) {
            return Some(ThreatInfo {
                is_domain_match: true,
                ..info.clone()
            });
        }
        let url_hash = sha256_hex(&cleaned);
        if let Some(info) = self.url_hashes.get(&url_hash) {
            return Some(ThreatInfo {
                is_domain_match: false,
                ..info.clone()
            });
        }
        None
    }
}

pub type SharedScamGuard = Mutex<ScamGuardState>;

fn parse_flagged_urls(raw: &str) -> (HashMap<String, ThreatInfo>, HashMap<String, ThreatInfo>) {
    let mut domains: HashMap<String, ThreatInfo> = HashMap::new();
    let mut urls: HashMap<String, ThreatInfo> = HashMap::new();
    let Ok(value) = serde_json::from_str::<serde_json::Value>(raw) else {
        return (domains, urls);
    };
    let Some(groups) = value.as_array() else {
        return (domains, urls);
    };
    let Some(flagged_urls) = groups.first().and_then(|g| g.as_array()) else {
        return (domains, urls);
    };
    for entry in flagged_urls {
        let threat_type = entry.get("type").and_then(|v| v.as_i64()).unwrap_or(4) as i32;
        let level = entry.get("level").and_then(|v| v.as_i64()).unwrap_or(1) as i32;
        let match_kind = entry.get("match").and_then(|v| v.as_i64()).unwrap_or(1);
        let info = ThreatInfo {
            threat_type,
            level,
            is_domain_match: match_kind == 1,
        };
        let Some(hashes) = entry.get("hashes").and_then(|h| h.as_array()) else {
            continue;
        };
        for hash in hashes.iter().filter_map(|h| h.as_str()) {
            if let Some(deleted) = hash.strip_prefix('-') {
                domains.remove(deleted);
                urls.remove(deleted);
            } else if match_kind == 1 {
                domains.insert(hash.to_string(), info.clone());
            } else {
                urls.insert(hash.to_string(), info.clone());
            }
        }
    }
    (domains, urls)
}

fn sha256_hex(input: &str) -> String {
    let digest = Sha256::digest(input.as_bytes());
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// scheme/`www.` removal + lowercase (UrlUtils.removeUrlPrefixes).
fn normalize(url: &str) -> String {
    let mut s = url.trim().to_lowercase();
    for prefix in ["https://", "http://"] {
        if let Some(rest) = s.strip_prefix(prefix) {
            s = rest.to_string();
            break;
        }
    }
    if let Some(rest) = s.strip_prefix("www.") {
        s = rest.to_string();
    }
    s
}

fn remove_query_and_fragment(url: &str) -> String {
    let mut s = url.to_string();
    if let Some(i) = s.find('?') {
        if i > 0 {
            s.truncate(i);
        }
    }
    if let Some(i) = s.find('#') {
        if i > 0 {
            s.truncate(i);
        }
    }
    s.trim_end_matches('/').to_string()
}

/// Last two labels of the host part (UrlUtils.extractDomain).
fn extract_domain(normalized_url: &str) -> String {
    let host = match normalized_url.find('/') {
        Some(i) if i > 0 => &normalized_url[..i],
        _ => normalized_url,
    };
    let parts: Vec<&str> = host.split('.').collect();
    if parts.len() > 1 {
        parts[parts.len() - 2..].join(".")
    } else {
        host.to_string()
    }
}

/// Fetches the database, updates the in-memory state and the cache file.
/// Returns the number of hashes now loaded.
pub async fn refresh(
    state: &SharedScamGuard,
    cache_path: &std::path::Path,
) -> Result<usize, String> {
    let response = reqwest::get(DATA_URL).await.map_err(|e| e.to_string())?;
    if !response.status().is_success() {
        return Err(format!("HTTP {}", response.status()));
    }
    let raw = response.text().await.map_err(|e| e.to_string())?;
    let count = {
        let mut guard = state.lock().unwrap_or_else(|p| p.into_inner());
        guard.replace_from_json(&raw);
        guard.entry_count()
    };
    if let Some(parent) = cache_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(cache_path, &raw);
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state_with_domain(domain: &str) -> ScamGuardState {
        let mut s = ScamGuardState::new();
        s.domain_hashes.insert(
            sha256_hex(domain),
            ThreatInfo {
                threat_type: 2,
                level: 1,
                is_domain_match: true,
            },
        );
        s
    }

    #[test]
    fn detects_domain_match_despite_subdomain_www_and_query() {
        let s = state_with_domain("evil-example.com");
        let hit = s.check_url("https://www.pay.evil-example.com/login?ref=1#top");
        assert!(hit.is_some());
        assert_eq!(hit.unwrap().threat_type, 2);
    }

    #[test]
    fn specific_url_match_only_on_exact_path() {
        let mut s = ScamGuardState::new();
        s.url_hashes.insert(
            sha256_hex("bad.example.com/login"),
            ThreatInfo {
                threat_type: 1,
                level: 2,
                is_domain_match: false,
            },
        );
        assert!(s.check_url("https://bad.example.com/login").is_some());
        assert!(s.check_url("https://bad.example.com/other").is_none());
        assert!(s.check_url("https://good.example.com/login").is_none());
    }

    #[test]
    fn parser_handles_delete_prefix() {
        let h = sha256_hex("gone.example.com");
        let json = format!(
            r#"[[{{"hashes":["{h}","-{}"],"type":2,"match":1,"level":1}}]]"#,
            sha256_hex("other.example.com")
        );
        let (domains, _urls) = parse_flagged_urls(&json);
        assert!(domains.contains_key(&h));
    }

    #[test]
    fn extract_domain_takes_last_two_labels() {
        assert_eq!(extract_domain("a.b.example.com/x"), "example.com");
        assert_eq!(extract_domain("example.com"), "example.com");
    }
}
