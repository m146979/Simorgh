//! Madify Tauri shell — Rust backend.
//!
//! Browser logic lives here as commands; the frontend is a thin view.
//! Step 1: `app_info` proved the JS <-> Rust bridge.
//! Step 3a (this commit): tab registry (in-memory state), URL
//! normalization, and home-page sky colors moved from JS into Rust.
//! (touch: force asset re-embed after frontend-only changes; Brave-style UI, shields stats)

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

mod scam_guard;
use scam_guard::SharedScamGuard;

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[derive(Serialize)]
struct AppInfo {
    name: &'static str,
    version: &'static str,
    engine: &'static str,
    os: &'static str,
    arch: &'static str,
}

/// Basic identity of the running shell, shown on the home page.
#[tauri::command]
fn app_info() -> AppInfo {
    AppInfo {
        name: "Simorgh",
        version: env!("CARGO_PKG_VERSION"),
        engine: "tauri-rust",
        os: std::env::consts::OS,
        arch: std::env::consts::ARCH,
    }
}

// ---------------------------------------------------------------------------
// Tabs (in-memory; persistence via SQLite comes in a later step)
// ---------------------------------------------------------------------------

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Tab {
    id: String,
    is_private: bool,
    created_at: u64,
    /// Epoch seconds when an Ember tab burns itself; 0 = no deadline.
    burn_at: u64,
}

struct TabState(Mutex<Vec<Tab>>);

impl TabState {
    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<Tab>> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }
}

/// Creates a tab and returns the full tab list (id + flags).
#[tauri::command]
fn create_tab(state: tauri::State<'_, TabState>, is_private: bool) -> Vec<Tab> {
    let mut tabs = state.lock();
    let secs = now_secs();
    let id = format!("tab-{}-{}", tabs.len() + 1, secs);
    tabs.push(Tab {
        id,
        is_private,
        created_at: secs,
        burn_at: 0,
    });
    tabs.clone()
}

/// Creates an Ember tab: a private tab that burns itself (removed
/// from the registry, browsing data cleared) after `seconds`.
#[tauri::command]
fn create_ember_tab(
    app: tauri::AppHandle,
    state: tauri::State<'_, TabState>,
    seconds: u64,
) -> Vec<Tab> {
    use tauri::Manager;
    let secs = now_secs();
    let (tab_id, all) = {
        let mut tabs = state.lock();
        let id = format!("tab-{}-{}", tabs.len() + 1, secs);
        tabs.push(Tab {
            id: id.clone(),
            is_private: true,
            created_at: secs,
            burn_at: secs + seconds,
        });
        (id, tabs.clone())
    };

    let app_clone = app.clone();
    let _ = tauri::async_runtime::spawn_blocking(move || {
        std::thread::sleep(std::time::Duration::from_secs(seconds));
        let burned = if let Some(state) = app_clone.try_state::<TabState>() {
            let mut tabs = state.lock();
            let before = tabs.len();
            tabs.retain(|t| t.id != tab_id);
            tabs.len() != before
        } else {
            false
        };
        if burned {
            if let Some(window) = app_clone.get_webview_window("main") {
                let _ = window.clear_all_browsing_data();
            }
        }
    });

    all
}

/// Lists all open tabs.
#[tauri::command]
fn list_tabs(state: tauri::State<'_, TabState>) -> Vec<Tab> {
    state.lock().clone()
}

/// Closes one tab by id; returns the remaining tabs.
#[tauri::command]
fn close_tab(state: tauri::State<'_, TabState>, id: String) -> Vec<Tab> {
    let mut tabs = state.lock();
    tabs.retain(|t| t.id != id);
    tabs.clone()
}

// ---------------------------------------------------------------------------
// URL normalization (same rules as the Kotlin build)
// ---------------------------------------------------------------------------

fn percent_encode_query(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Turns address-bar input into a URL: bare hosts get `https://`,
/// anything else becomes a DuckDuckGo search.
#[tauri::command]
fn normalize_url(input: String) -> String {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return "about:blank".to_string();
    }
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        return trimmed.to_string();
    }
    let looks_like_host = !trimmed.contains(' ')
        && (trimmed.contains('.') || trimmed.contains("localhost"))
        && !trimmed.contains('?');
    if looks_like_host {
        format!("https://{trimmed}")
    } else {
        format!(
            "https://html.duckduckgo.com/html/?q={}",
            percent_encode_query(trimmed)
        )
    }
}

// ---------------------------------------------------------------------------
// Home-page sky (Living Crater colors by hour of day)
// ---------------------------------------------------------------------------

#[derive(Serialize)]
struct SkyColors {
    top: &'static str,
    bottom: &'static str,
    sun: &'static str,
}

/// Sky gradient + sun/moon color for the volcano home page.
#[tauri::command]
fn home_sky(hour: u32) -> SkyColors {
    match hour {
        9..=16 => SkyColors {
            top: "#2e4a6b",
            bottom: "#9fc5e8",
            sun: "#ffd166",
        },
        6..=19 => SkyColors {
            top: "#7a4a63",
            bottom: "#ffb37a",
            sun: "#ffb37a",
        },
        _ => SkyColors {
            top: "#14101f",
            bottom: "#241a33",
            sun: "#e8e4f5",
        },
    }
}

// ---------------------------------------------------------------------------
// Persistent store: history + bookmarks (JSON file in the app-data dir)
// ---------------------------------------------------------------------------

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct HistoryEntry {
    id: u64,
    title: String,
    url: String,
    visited_at: u64,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Bookmark {
    id: u64,
    title: String,
    url: String,
    created_at: u64,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DownloadEntry {
    id: u64,
    file_name: String,
    url: String,
    #[serde(default)]
    size: u64,
    added_at: u64,
}

fn default_true() -> bool {
    true
}

fn default_theme() -> String {
    "madify".to_string()
}

fn default_lang() -> String {
    "en".to_string()
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Persisted {
    history: Vec<HistoryEntry>,
    bookmarks: Vec<Bookmark>,
    next_history_id: u64,
    next_bookmark_id: u64,
    #[serde(default)]
    downloads: Vec<DownloadEntry>,
    #[serde(default)]
    next_download_id: u64,
    #[serde(default = "default_true")]
    adblock_enabled: bool,
    #[serde(default = "default_theme")]
    theme: String,
    #[serde(default)]
    desktop_mode: bool,
    #[serde(default)]
    blocked_attempts: u64,
    #[serde(default = "default_true")]
    scam_protection_enabled: bool,
    #[serde(default = "default_lang")]
    language: String,
}

impl Default for Persisted {
    fn default() -> Self {
        Self {
            history: Vec::new(),
            bookmarks: Vec::new(),
            next_history_id: 0,
            next_bookmark_id: 0,
            downloads: Vec::new(),
            next_download_id: 0,
            adblock_enabled: true,
            theme: default_theme(),
            desktop_mode: false,
            blocked_attempts: 0,
            scam_protection_enabled: true,
            language: default_lang(),
        }
    }
}

struct StoreState {
    path: PathBuf,
    data: Mutex<Persisted>,
}

impl StoreState {
    fn load(path: PathBuf) -> Self {
        let data = std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        Self {
            path,
            data: Mutex::new(data),
        }
    }

    fn save(&self, data: &Persisted) -> Result<(), String> {
        let json = serde_json::to_string_pretty(data).map_err(|e| e.to_string())?;
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        std::fs::write(&self.path, json).map_err(|e| e.to_string())
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Persisted> {
        self.data.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Re-reads the store file (the native BrowserActivity may have
    /// written history/bookmarks while the shell was paused).
    fn reload_from_disk(&self) {
        if let Ok(raw) = std::fs::read_to_string(&self.path) {
            if let Ok(fresh) = serde_json::from_str::<Persisted>(&raw) {
                *self.data.lock().unwrap_or_else(|p| p.into_inner()) = fresh;
            }
        }
    }
}

/// Records a visit (skipped for private tabs and blank/about URLs).
/// Returns history newest-first.
#[tauri::command]
fn add_history(
    store: tauri::State<'_, StoreState>,
    title: String,
    url: String,
    is_private: bool,
) -> Result<Vec<HistoryEntry>, String> {
    if is_private || url.trim().is_empty() || url.starts_with("about:") {
        return Ok(list_history_inner(&store));
    }
    let mut data = store.lock();
    data.next_history_id += 1;
    let id = data.next_history_id;
    data.history.push(HistoryEntry {
        id,
        title: if title.trim().is_empty() { url.clone() } else { title },
        url,
        visited_at: now_secs(),
    });
    store.save(&data)?;
    Ok(data.history.iter().rev().cloned().collect())
}

/// Records a finished page load with its real document title.
/// Updates the matching pending entry (added on Enter) instead of
/// duplicating it; used by the on_page_load hook.
fn record_loaded_page(store: &StoreState, title: &str, url: &str) {
    fn norm(u: &str) -> &str {
        u.trim_end_matches('/')
    }
    let mut data = store.lock();
    if let Some(last) = data.history.last_mut() {
        if norm(&last.url) == norm(url) {
            if !title.trim().is_empty() {
                last.title = title.to_string();
            }
            let _ = store.save(&data);
            return;
        }
    }
    data.next_history_id += 1;
    let id = data.next_history_id;
    data.history.push(HistoryEntry {
        id,
        title: if title.trim().is_empty() {
            url.to_string()
        } else {
            title.to_string()
        },
        url: url.to_string(),
        visited_at: now_secs(),
    });
    let _ = store.save(&data);
}

fn list_history_inner(store: &StoreState) -> Vec<HistoryEntry> {
    store.lock().history.iter().rev().cloned().collect()
}

/// History, newest first.
#[tauri::command]
fn list_history(store: tauri::State<'_, StoreState>) -> Vec<HistoryEntry> {
    list_history_inner(&store)
}

/// Clears all history.
#[tauri::command]
fn clear_history(store: tauri::State<'_, StoreState>) -> Result<(), String> {
    let mut data = store.lock();
    data.history.clear();
    store.save(&data)
}

/// Adds a bookmark (deduplicated by URL). Returns all bookmarks.
#[tauri::command]
fn add_bookmark(
    store: tauri::State<'_, StoreState>,
    title: String,
    url: String,
) -> Result<Vec<Bookmark>, String> {
    let mut data = store.lock();
    if !data.bookmarks.iter().any(|b| b.url == url) {
        data.next_bookmark_id += 1;
        let id = data.next_bookmark_id;
        data.bookmarks.push(Bookmark {
            id,
            title: if title.trim().is_empty() { url.clone() } else { title },
            url,
            created_at: now_secs(),
        });
        store.save(&data)?;
    }
    Ok(data.bookmarks.clone())
}

/// All bookmarks, oldest first.
#[tauri::command]
fn list_bookmarks(store: tauri::State<'_, StoreState>) -> Vec<Bookmark> {
    store.lock().bookmarks.clone()
}

/// Removes a bookmark by URL. Returns the remaining bookmarks.
#[tauri::command]
fn delete_bookmark(
    store: tauri::State<'_, StoreState>,
    url: String,
) -> Result<Vec<Bookmark>, String> {
    let mut data = store.lock();
    data.bookmarks.retain(|b| b.url != url);
    store.save(&data)?;
    Ok(data.bookmarks.clone())
}

/// Turns Motmaenbash scam protection on or off and persists it.
#[tauri::command]
fn set_scam_protection_enabled(
    store: tauri::State<'_, StoreState>,
    scam: tauri::State<'_, SharedScamGuard>,
    enabled: bool,
) -> Result<Settings, String> {
    {
        let mut data = store.lock();
        data.scam_protection_enabled = enabled;
        store.save(&data)?;
    }
    Ok(settings_snapshot(&store, &scam))
}

/// Sets the UI language ("en" default, "fa" for Persian).
#[tauri::command]
fn set_language(
    store: tauri::State<'_, StoreState>,
    scam: tauri::State<'_, SharedScamGuard>,
    lang: String,
) -> Result<Settings, String> {
    let lang = if lang == "fa" { "fa" } else { "en" }.to_string();
    {
        let mut data = store.lock();
        data.language = lang;
        store.save(&data)?;
    }
    Ok(settings_snapshot(&store, &scam))
}

/// Checks (check_only) or requests the Android default-browser
/// role via the native plugin. Desktop always returns false.
#[tauri::command]
fn request_default_browser(
    app: tauri::AppHandle,
    check_only: bool,
) -> Result<bool, String> {
    #[cfg(target_os = "android")]
    {
        use tauri_plugin_madify_webview::MadifyWebviewExt;
        return app
            .madify_webview()
            .request_default_browser(check_only)
            .map_err(|e| e.to_string());
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = check_only;
        Ok(false)
    }
}

/// Fetches the latest Motmaenbash database now; returns entry count.
#[tauri::command]
async fn refresh_scam_db(
    scam: tauri::State<'_, SharedScamGuard>,
) -> Result<usize, String> {
    let path = scam
        .lock()
        .map(|s| s.cache_path.clone())
        .unwrap_or_else(|p| p.into_inner().cache_path.clone());
    scam_guard::refresh(scam.inner(), &path).await
}

// ---------------------------------------------------------------------------
// Page loading: a dedicated "browser" window so the shell UI (which lives
// in the main window's WebView) is never navigated away.
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// Ad/tracker guard (top-level navigation level; same starter list as the
// Kotlin build's AdBlock.kt)
// ---------------------------------------------------------------------------

fn is_blocked_host(url: &tauri::Url) -> bool {
    let Some(host) = url.host_str() else {
        return false;
    };
    let host = host.to_lowercase();
    tauri_plugin_madify_webview::BLOCKED_SUFFIXES
        .iter()
        .any(|suffix| host == *suffix || host.ends_with(&format!(".{suffix}")))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Settings {
    adblock_enabled: bool,
    theme: String,
    desktop_mode: bool,
    blocked_attempts: u64,
    scam_protection_enabled: bool,
    scam_db_entries: usize,
    language: String,
}

fn settings_snapshot(store: &StoreState, scam: &SharedScamGuard) -> Settings {
    let data = store.lock();
    let scam_db_entries = scam
        .lock()
        .map(|s| s.entry_count())
        .unwrap_or_else(|p| p.into_inner().entry_count());
    Settings {
        adblock_enabled: data.adblock_enabled,
        theme: data.theme.clone(),
        desktop_mode: data.desktop_mode,
        blocked_attempts: data.blocked_attempts,
        scam_protection_enabled: data.scam_protection_enabled,
        scam_db_entries,
        language: data.language.clone(),
    }
}

/// Current persisted settings.
#[tauri::command]
fn get_settings(
    store: tauri::State<'_, StoreState>,
    scam: tauri::State<'_, SharedScamGuard>,
) -> Settings {
    settings_snapshot(&store, &scam)
}

/// Address-bar suggestion: bookmarks and history first, then
/// well-known sites. Ranked by host-prefix match, then source.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Suggestion {
    title: String,
    url: String,
    source: &'static str,
}

fn rank_suggestions(
    candidates: Vec<(String, String, &'static str)>,
    query: &str,
) -> Vec<Suggestion> {
    let q = query.trim().to_lowercase();
    let mut seen = std::collections::HashSet::new();
    let mut scored: Vec<(u8, u8, Suggestion)> = Vec::new();
    for (title, url, source) in candidates {
        let key = url.trim_end_matches('/').to_lowercase();
        if !seen.insert(key.clone()) {
            continue;
        }
        let host = key
            .strip_prefix("https://")
            .or_else(|| key.strip_prefix("http://"))
            .unwrap_or(&key)
            .strip_prefix("www.")
            .unwrap_or(&key);
        let host = host.split('/').next().unwrap_or(host);
        let score = if q.is_empty() {
            3
        } else if host.starts_with(&q) {
            0
        } else if key.contains(&q) {
            1
        } else if title.to_lowercase().contains(&q) {
            2
        } else {
            continue;
        };
        let source_rank = match source {
            "bookmark" => 0,
            "history" => 1,
            _ => 2,
        };
        scored.push((
            score,
            source_rank,
            Suggestion { title, url, source },
        ));
    }
    scored.sort_by_key(|(score, rank, _)| (*score, *rank));
    scored.truncate(8);
    scored.into_iter().map(|(_, _, s)| s).collect()
}

#[tauri::command]
fn suggest_addresses(
    store: tauri::State<'_, StoreState>,
    query: String,
) -> Vec<Suggestion> {
    let (bookmarks, history) = {
        let data = store.lock();
        (data.bookmarks.clone(), data.history.clone())
    };
    let mut candidates: Vec<(String, String, &'static str)> = Vec::new();
    for b in &bookmarks {
        candidates.push((b.title.clone(), b.url.clone(), "bookmark"));
    }
    for h in history.iter().rev() {
        candidates.push((h.title.clone(), h.url.clone(), "history"));
    }
    for (title, url) in tauri_plugin_madify_webview::POPULAR_SITES {
        candidates.push((title.to_string(), url.to_string(), "popular"));
    }
    rank_suggestions(candidates, &query)
}

/// Turns the ad/tracker guard on or off and persists the choice.
#[tauri::command]
fn set_adblock_enabled(
    store: tauri::State<'_, StoreState>,
    scam: tauri::State<'_, SharedScamGuard>,
    enabled: bool,
) -> Result<Settings, String> {
    {
        let mut data = store.lock();
        data.adblock_enabled = enabled;
        store.save(&data)?;
    }
    Ok(settings_snapshot(&store, &scam))
}

/// Sets the UI theme by id and persists it.
#[tauri::command]
fn set_theme(
    store: tauri::State<'_, StoreState>,
    scam: tauri::State<'_, SharedScamGuard>,
    theme: String,
) -> Result<Settings, String> {
    {
        let mut data = store.lock();
        data.theme = theme;
        store.save(&data)?;
    }
    Ok(settings_snapshot(&store, &scam))
}

/// Turns desktop-site mode on or off (forwarded to the Android
/// browser activity as a desktop user agent).
#[tauri::command]
fn set_desktop_mode(
    store: tauri::State<'_, StoreState>,
    scam: tauri::State<'_, SharedScamGuard>,
    enabled: bool,
) -> Result<Settings, String> {
    {
        let mut data = store.lock();
        data.desktop_mode = enabled;
        store.save(&data)?;
    }
    Ok(settings_snapshot(&store, &scam))
}

/// Loads `url` in the main window's WebView.
///
/// Tauri 2.13 on Android cannot create a second window at runtime
/// ("failed to create window" — verified on the emulator, with the
/// window declared in config and with runtime creation, with both
/// singleTask and standard launch modes). So for now the single
/// WebView navigates: the shell page stays in the WebView history,
/// and Android Back (handled by WryActivity) returns to it.
/// Keeping persistent chrome over a remote page needs a native
/// Android plugin with its own WebView — a later step.
#[tauri::command]
fn open_page(
    app: tauri::AppHandle,
    store: tauri::State<'_, StoreState>,
    scam: tauri::State<'_, SharedScamGuard>,
    url: String,
) -> Result<String, String> {
    use tauri::Manager;
    let parsed = match url.parse::<tauri::Url>() {
        Ok(u) => u,
        Err(e) => return Err(e.to_string()),
    };
    let adblock_on = store.lock().adblock_enabled;
    if adblock_on && is_blocked_host(&parsed) {
        {
            let mut data = store.lock();
            data.blocked_attempts += 1;
            let _ = store.save(&data);
        }
        return Err(format!(
            "blocked: ad/tracker domain {}",
            parsed.host_str().unwrap_or("?")
        ));
    }
    if store.lock().scam_protection_enabled {
        let hit = scam
            .lock()
            .map(|s| s.check_url(&url))
            .unwrap_or_else(|p| p.into_inner().check_url(&url));
        if let Some(info) = hit {
            {
                let mut data = store.lock();
                data.blocked_attempts += 1;
                let _ = store.save(&data);
            }
            return Err(format!(
                "blocked ({}) {}: {}",
                scam_guard::threat_type_name(info.threat_type),
                if info.is_domain_match { "domain" } else { "url" },
                parsed.host_str().unwrap_or("?")
            ));
        }
    }
    // Android: delegate to the native plugin activity, which hosts
    // its own WebView + toolbar above this shell.
    #[cfg(target_os = "android")]
    {
        use tauri_plugin_madify_webview::MadifyWebviewExt;
        let (adblock_enabled, desktop_mode) = {
            let data = store.lock();
            (data.adblock_enabled, data.desktop_mode)
        };
        app.madify_webview()
            .open_browser(&url, adblock_enabled, desktop_mode)
            .map_err(|e| e.to_string())?;
        return Ok("opened-browser".to_string());
    }

    #[cfg(not(target_os = "android"))]
    {
        let window = app
            .get_webview_window("main")
            .ok_or_else(|| "main window not found".to_string())?;
        window.navigate(parsed).map_err(|e| e.to_string())?;
        Ok("navigated".to_string())
    }
    #[cfg(target_os = "android")]
    {
        unreachable!()
    }
}

// ---------------------------------------------------------------------------
// Downloads (Rust-side fetch into app-data/downloads; recorded in store)
// ---------------------------------------------------------------------------

/// Downloads `url` into the app-data downloads folder and records it.
/// Returns the stored entry (final file name differs if it existed).
#[tauri::command]
async fn download_url(
    app: tauri::AppHandle,
    store: tauri::State<'_, StoreState>,
    url: String,
) -> Result<DownloadEntry, String> {
    use tauri::Manager;

    let parsed = match url.parse::<tauri::Url>() {
        Ok(u) => u,
        Err(e) => return Err(e.to_string()),
    };
    let file_name = parsed
        .path_segments()
        .and_then(|s| s.last().map(|s| s.to_string()))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "index".to_string())
        .replace(['/', '\\'], "_");

    let response = reqwest::get(&url).await.map_err(|e| e.to_string())?;
    if !response.status().is_success() {
        return Err(format!("HTTP {}", response.status()));
    }
    let bytes = response.bytes().await.map_err(|e| e.to_string())?;

    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("downloads");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

    // Deduplicate: name.ext, name (1).ext, ...
    let (stem, ext) = match file_name.rfind('.') {
        Some(i) => (file_name[..i].to_string(), file_name[i..].to_string()),
        None => (file_name.clone(), String::new()),
    };
    let mut candidate = file_name.clone();
    let mut n = 1u32;
    while dir.join(&candidate).exists() {
        candidate = format!("{stem} ({n}){ext}");
        n += 1;
    }

    let path = dir.join(&candidate);
    std::fs::write(&path, &bytes).map_err(|e| e.to_string())?;

    let entry = {
        let mut data = store.lock();
        data.next_download_id += 1;
        let entry = DownloadEntry {
            id: data.next_download_id,
            file_name: candidate,
            url: url.clone(),
            size: bytes.len() as u64,
            added_at: now_secs(),
        };
        data.downloads.push(entry.clone());
        store.save(&data)?;
        entry
    };
    Ok(entry)
}

/// All recorded downloads, newest first.
#[tauri::command]
fn list_downloads(store: tauri::State<'_, StoreState>) -> Vec<DownloadEntry> {
    store.lock().downloads.iter().rev().cloned().collect()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_madify_webview::init())
        .manage(TabState(Mutex::new(Vec::new())))
        .on_window_event(|window, event| {
            use tauri::Manager;
            if matches!(event, tauri::WindowEvent::Focused(true)) {
                if let Some(store) = window.try_state::<StoreState>() {
                    store.reload_from_disk();
                }
            }
        })
        .setup(|app| {
            use tauri::Manager;
            let dir = app.path().app_data_dir()?;
            let store = StoreState::load(dir.join("madify-store.json"));
            app.manage(store);

            // Scam database: load the cached copy now, then refresh
            // it from GitHub in the background (every launch).
            let cache_path = dir.join(scam_guard::CACHE_FILE);
            let scam_state = scam_guard::ScamGuardState::load_from_cache(&cache_path);
            app.manage(Mutex::new(scam_state));
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                use tauri::Emitter;
                if let Some(scam) = handle.try_state::<SharedScamGuard>() {
                    if let Ok(count) = scam_guard::refresh(scam.inner(), &cache_path).await {
                        let _ = handle.emit("scam-db-updated", count);
                    }
                }
            });
            Ok(())
        })
        .on_page_load(|webview, payload| {
            use tauri::Manager;
            use tauri::webview::PageLoadEvent;
            if !matches!(payload.event(), PageLoadEvent::Finished) {
                return;
            }
            let url = payload.url().clone();
            let is_remote = matches!(url.scheme(), "http" | "https")
                && url.host_str() != Some("tauri.localhost");
            if !is_remote {
                return;
            }
            let app = webview.app_handle().clone();
            let url_string = url.to_string();
            let _ = webview.eval_with_callback("document.title", move |result| {
                let title = serde_json::from_str::<String>(&result)
                    .unwrap_or_else(|_| result.trim_matches('"').to_string());
                if let Some(store) = app.try_state::<StoreState>() {
                    record_loaded_page(&store, &title, &url_string);
                }
            });
        })
        .invoke_handler(tauri::generate_handler![
            app_info,
            create_tab,
            create_ember_tab,
            list_tabs,
            close_tab,
            normalize_url,
            home_sky,
            add_history,
            list_history,
            clear_history,
            add_bookmark,
            list_bookmarks,
            delete_bookmark,
            open_page,
            download_url,
            list_downloads,
            get_settings,
            set_adblock_enabled,
            set_theme,
            set_desktop_mode,
            set_scam_protection_enabled,
            refresh_scam_db,
            set_language,
            request_default_browser,
            suggest_addresses
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod suggest_tests {
    use super::rank_suggestions;

    fn sample() -> Vec<(String, String, &'static str)> {
        vec![
            ("My GitHub Mirror".into(), "https://git.example.com".into(), "bookmark"),
            ("GitHub".into(), "https://github.com".into(), "history"),
            ("GitLab".into(), "https://gitlab.com".into(), "popular"),
            ("Google".into(), "https://www.google.com".into(), "popular"),
        ]
    }

    #[test]
    fn prefix_host_wins_then_bookmark_then_history_then_popular() {
        let out = rank_suggestions(sample(), "git");
        assert_eq!(out.len(), 3);
        assert_eq!(out[0].url, "https://git.example.com");
        assert_eq!(out[0].source, "bookmark");
        assert_eq!(out[1].url, "https://github.com");
        assert_eq!(out[2].url, "https://gitlab.com");
    }

    #[test]
    fn empty_query_lists_bookmarks_first() {
        let out = rank_suggestions(sample(), "");
        assert_eq!(out[0].source, "bookmark");
        assert_eq!(out[1].source, "history");
    }

    #[test]
    fn title_match_and_dedup() {
        let mut cands = sample();
        cands.push(("GitHub".into(), "https://github.com/".into(), "popular"));
        let out = rank_suggestions(cands, "hub");
        assert!(out.iter().any(|s| s.url == "https://github.com"));
        assert_eq!(out.iter().filter(|s| s.source == "history").count(), 1);
    }
}
