//! Madify native WebView plugin.
//!
//! On Android, `open_browser` starts a native `BrowserActivity`
//! hosting its own WebView with a small native toolbar, so the
//! Tauri shell (in the main activity) stays alive underneath.
//! On desktop it is a no-op — the app navigates its main window.

use tauri::{Manager, Runtime, plugin::TauriPlugin};


#[cfg(mobile)]
use tauri::plugin::PluginHandle;

#[cfg(target_os = "android")]
const PLUGIN_IDENTIFIER: &str = "com.madriztra.madifywebview";

/// Ad/tracker host suffixes blocked by the browser. Single source
/// of truth owned by Rust: the app uses it for navigation guarding
/// and passes it to the Android activity, which owns no list.
pub const BLOCKED_SUFFIXES: &[&str] = &[
    "doubleclick.net",
    "googlesyndication.com",
    "googleadservices.com",
    "googletagservices.com",
    "amazon-adsystem.com",
    "facebook.net",
    "connect.facebook.net",
    "analytics.twitter.com",
    "cdn.taboola.com",
    "taboola.com",
    "outbrain.com",
    "cdn.outbrain.com",
    "pubmatic.com",
    "rubiconproject.com",
    "openx.net",
    "criteo.com",
    "criteo.net",
    "scorecardresearch.com",
    "quantserve.com",
    "googletagmanager.com",
    "adnxs.com",
    "adsrvr.org",
    "casalemedia.com",
    "moatads.com",
    "adsafeprotected.com",
    "imasdk.googleapis.com",
];

/// Access to the native browser activity.
pub struct MadifyWebview<R: Runtime> {
    #[cfg(not(mobile))]
    _marker: std::marker::PhantomData<fn() -> R>,
    #[cfg(mobile)]
    handle: PluginHandle<R>,
}

impl<R: Runtime> MadifyWebview<R> {
    /// Opens `url` in the native browser activity (mobile only).
    /// `adblock_enabled` is forwarded so the activity can intercept
    /// ad/tracker subresource requests itself.
    pub fn open_browser(
        &self,
        url: &str,
        adblock_enabled: bool,
        desktop_mode: bool,
    ) -> Result<(), Box<dyn std::error::Error>> {
        #[cfg(mobile)]
        {
            let _: serde_json::Value = self.handle.run_mobile_plugin(
                "openBrowser",
                serde_json::json!({
                    "url": url,
                    "adblockEnabled": adblock_enabled,
                    "desktopEnabled": desktop_mode,
                    "blockedSuffixes": BLOCKED_SUFFIXES.join(","),
                }),
            )
            .map_err(|e| Box::new(e) as Box<dyn std::error::Error>)?;
        }
        #[cfg(not(mobile))]
        {
            let _ = (url, adblock_enabled, desktop_mode);
        }
        Ok(())
    }

    /// Whether we hold the default-browser role; with
    /// `check_only=false` also shows the system role dialog.
    pub fn request_default_browser(
        &self,
        check_only: bool,
    ) -> Result<bool, Box<dyn std::error::Error>> {
        #[cfg(mobile)]
        {
            let value: serde_json::Value = self.handle.run_mobile_plugin(
                "requestDefaultBrowser",
                serde_json::json!({ "checkOnly": check_only }),
            )
            .map_err(|e| Box::new(e) as Box<dyn std::error::Error>)?;
            return Ok(value
                .get("held")
                .and_then(|v| v.as_bool())
                .unwrap_or(false));
        }
        #[cfg(not(mobile))]
        {
            let _ = check_only;
            Ok(false)
        }
    }
}

/// Extensions to [`tauri::App`]/[`tauri::AppHandle`] to access the plugin.
pub trait MadifyWebviewExt<R: Runtime> {
    fn madify_webview(&self) -> &MadifyWebview<R>;
}

impl<R: Runtime, T: Manager<R>> MadifyWebviewExt<R> for T {
    fn madify_webview(&self) -> &MadifyWebview<R> {
        self.state::<MadifyWebview<R>>().inner()
    }
}

#[tauri::command]
async fn open_browser<R: Runtime>(app: tauri::AppHandle<R>, url: String) -> Result<(), String> {
    app.madify_webview()
        .open_browser(&url, false, false)
        .map_err(|e| e.to_string())
}

/// Checks (check_only) or requests (shows the system dialog for)
/// the Android default-browser role. Returns whether we hold it.
#[tauri::command]
async fn request_default_browser<R: Runtime>(
    app: tauri::AppHandle<R>,
    check_only: bool,
) -> Result<bool, String> {
    app.madify_webview()
        .request_default_browser(check_only)
        .map_err(|e| e.to_string())
}

/// Initializes the plugin.
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    tauri::plugin::Builder::new("madify-webview")
        .setup(|app, api| {
            #[cfg(target_os = "android")]
            let handle = api.register_android_plugin(PLUGIN_IDENTIFIER, "MadifyWebviewPlugin")?;

            app.manage(MadifyWebview {
                #[cfg(not(mobile))]
                _marker: std::marker::PhantomData::<fn() -> R>,
                #[cfg(mobile)]
                handle,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![open_browser, request_default_browser])
        .build()
}
