# Simorgh — Tauri/Rust browser

A step-by-step rewrite of the Madify Android client as a Tauri 2 app,
renamed **Simorgh** (display name/product name; the internal bundle
identifier and Android namespace are unchanged so existing installs
and their data carry over):
web frontend (HTML/CSS/JS) + all browser logic in Rust commands.
The earlier Kotlin/Compose version lives in `..\Madify-Android` and
stays untouched as the reference implementation.

## Step 1 (done): skeleton that builds and runs

- `src-tauri/` — Rust crate: `lib.rs` exposes one command, `app_info`,
  proving the JS <-> Rust bridge (`invoke("app_info")`).
- `src/` — vanilla frontend: Madify home page (volcano whose sky follows
  the local hour), address bar, bottom toolbar. `env(safe-area-inset-*)`
  keeps content clear of status/nav bars on edge-to-edge Android.
- Verified: `cargo build` (desktop, WebView2) produces a working
  `madify-tauri.exe`; the window opens with title "Madify".
- Android Rust targets installed: `aarch64-linux-android`,
  `x86_64-linux-android` (emulator). NDK 29 is in the local SDK.

## Step 2 (done): Android APK builds and runs on the emulator

- `cargo tauri android init` generated `src-tauri/gen/android`;
  `cargo tauri android build --apk --target x86_64 --debug --ci`
  produced `app-universal-debug.apk` (copied to `Madify-Tauri.apk`).
- Installed on the `madify_test` AVD and launched. Verified through
  the WebView DevTools socket (uiautomator/screencap can't see into a
  Tauri WebView on this emulator): page title "Madify" at
  `http://tauri.localhost/`, and the Rust command answered in-page:
  `Madify 0.1.0 · tauri-rust · android/x86_64`.
- Local patches needed on this machine (reapply after any regen):
  Google-Maven URLs in `gen/android/build.gradle.kts` and
  `gen/android/buildSrc/build.gradle.kts` point at the Aliyun mirror
  (`dl.google.com` is unreachable), and `compileSdk` is
  `release(37) { minorApiLevel = 2 }` in the app module and in the
  cargo-registry `tauri-2.13.1/mobile/android/build.gradle.kts`
  because only the android-37.2 platform is installed.

## Step 3a (done): browser logic moves into Rust

- `normalize_url` — address-bar rules (host vs DuckDuckGo search,
  percent-encoding) now in Rust; the JS Enter handler just calls it.
- `home_sky(hour)` — volcano sky/sun colors by hour come from Rust.
- Tab registry in Rust state (`Mutex<Vec<Tab>>`): `create_tab`,
  `list_tabs`, `close_tab` commands; the toolbar buttons drive it.
- Verified on the emulator via CDP: `example.com` →
  `https://example.com`, free text → encoded DuckDuckGo search URL,
  full URLs pass through, and tab count goes 1 → 2 in Rust state.
  Rust is now 182 of 400 app-code lines (45.5%).

## Step 3b (done): history + bookmarks in Rust, persisted to disk

- Rust store (`madify-store.json` in the app-data dir, loaded at
  startup, rewritten on every mutation): `add_history` (skips
  private/blank/about URLs), `list_history`, `clear_history`,
  `add_bookmark` (deduped by URL), `list_bookmarks`,
  `delete_bookmark`.
- Frontend: Enter records history, the star button toggles the
  bookmark for the current URL, the history toolbar button shows
  the count + latest entry from Rust.
- Verified on the emulator: navigate → history 1, star → bookmark
  ★ (bookmarks 1); after force-stop + relaunch the history is still
  there (`history (1) · latest https://example.com`) and a new
  navigation makes it 2. Rust is now 344 of 606 app-code lines (56.8%).

## Step 3 (done, with a platform caveat): real pages load

- `open_page(url)` in Rust navigates the main window's WebView.
  Verified on the emulator: entering `example.com` loads the real
  page ("Example Domain", https://example.com/) and Android Back
  returns to the Madify shell (it stays in WebView history).
- Finding: Tauri 2.13 on Android cannot create a second window —
  runtime creation and a config-declared second window both fail
  with "failed to create window" (the config variant panics at
  startup), under both singleTask and standard launch modes.
  So while a remote page is shown there is no shell chrome; Back
  is the way home. Persistent chrome over remote pages needs a
  native Android plugin hosting its own WebView (later step).
- History is recorded when Enter is pressed, then the Rust
  `on_page_load` hook (Finished event, remote URLs only) reads
  `document.title` via `eval_with_callback` and updates that
  entry's title — verified on the emulator: after navigating to
  example.com and pressing Back, History shows
  `latest Example Domain (https://example.com)`.

## Step 4 (done): Rust-side downloads

- `download_url(url)` (reqwest + rustls): fetches the URL, derives
  a file name from the path, deduplicates (`name (1).ext`), writes
  it under `<app-data>/downloads/` and records it in the persisted
  store (`list_downloads` returns newest-first).
- Frontend toolbar ↓ button downloads the current/last URL and
  shows `downloaded <file> (<size> bytes)`.
- Verified on the emulator: `https://example.com/` downloaded as
  file `index` (577 bytes), present on disk and in the store JSON
  with its size/URL/timestamp.

## Step 5 (done): Rust ad-block guard + persisted setting

- `open_page` rejects top-level navigations to known ad/tracker
  hosts (suffix blocklist ported from the Kotlin `AdBlock.kt`)
  when the guard is on; the choice persists in the store
  (`adblockEnabled`, default on, including for pre-existing store
  files via a serde default).
- Frontend "Ad" toggle button drives `set_adblock_enabled` /
  `get_settings`. Verified on the emulator: blocked while on
  (`blocked: ad/tracker domain doubleclick.net`), allowed while
  off, blocked again after toggling back on. Note this guards
  page navigations, not subresource requests — Tauri has no
  shouldInterceptRequest hook; that needs the native plugin.

## Step 6 (done): private + Ember tabs in Rust

- `create_tab(is_private)` marks private tabs in the Rust registry;
  `create_ember_tab(seconds)` creates a private tab with a
  `burnAt` deadline and spawns a timer: at the deadline the tab is
  removed from the registry and `clear_all_browsing_data()` runs
  on the main WebView.
- Frontend: 🔒 creates a private tab, 🔥 creates a 5-minute Ember.
- Verified on the emulator with a 3-second Ember: registry showed
  `priv@-,priv@ember`, and after the deadline `priv@-` — the Ember
  burned itself while the normal private tab stayed.

## Step 7 (done): native Android plugin with its own WebView

- `plugins/tauri-plugin-madify-webview` — a hand-written Tauri
  mobile plugin (the CLI scaffolder is interactive-only, so the
  crate follows the official opener-plugin layout):
  Rust side `open_browser` via `run_mobile_plugin("openBrowser")`,
  Android side `MadifyWebviewPlugin` (Kotlin `@Command`) starting
  `BrowserActivity`.
- `BrowserActivity` hosts its own WebView with a persistent native
  toolbar: back, address field (keeps the current URL), Go,
  reload, and home (⌘ finishes back to the shell). System-bar
  insets are applied on both devices.
- `open_page` delegates to the plugin on Android; desktop keeps
  navigating the main window. Verified on the emulator:
  `opened-browser`, top activity
  `com.madriztra.madifywebview.BrowserActivity`, address field
  showing the loaded URL, Back returning to the shell.

## Step 8 (done): subresource ad-block + native downloads

- `BrowserActivity` implements `shouldInterceptRequest`: when the
  persisted Rust setting is on, requests to ad/tracker hosts get
  an empty 200 response. The flag travels Rust → plugin → intent.
- Its `DownloadListener` enqueues to the system DownloadManager
  (public Downloads, cookies + UA forwarded, completion
  notification). Verified on the emulator: a script from
  doubleclick.net "loads" empty instead of erroring, and a
  `Content-Disposition: attachment` response landed as
  `test.txt` in `/sdcard/Download`. (PDFs no longer trigger
  downloads — current Android WebView renders them internally.)

## Step 9 (done): themes + desktop-site setting

- Persisted settings gained `theme` and `desktopMode`
  (`set_theme`, `set_desktop_mode`, `get_settings` returns all).
- Shell settings panel (gear button): six themes (Madify, Neon,
  Ocean, AMOLED, Sunset, Light) implemented as CSS variables,
  desktop-site toggle, ad-block toggle.
- Desktop mode is forwarded Rust → plugin → `BrowserActivity`,
  which sets a desktop Chrome user agent before loading.
- Verified on the emulator: Neon applied (`--bg #070b14`),
  browser page UA became `Windows NT 10.0`, theme survived a
  reinstall + restart, and resetting returned to Madify theme
  with the mobile UA.

## Step 10 (done): list panels (history/bookmarks/tabs/downloads)

- One slide-down panel in the shell renders Rust data:
  history rows (click reopens the page in `BrowserActivity`),
  bookmarks, downloads, and a tabs list with per-tab close
  (`close_tab` in Rust). Toolbar history/tabs buttons and the
  settings "Saved" row open the corresponding lists.
- Verified on the emulator: History shows 6 persisted rows with
  the real "Example Domain" title first, Downloads shows the
  recorded `index` file, Bookmarks 1 row, tabs 2 → close → 1,
  and clicking a history row brought `BrowserActivity` to front.

## Step 11 (done): optimized release APK (9.8 MB)

- `cargo tauri android build --apk --target x86_64` (release):
  Rust compiled with LTO/strip, R8-minified Kotlin. Two R8 fixes
  in the plugin's `consumer-rules.pro`: `-dontwarn java.beans.**`
  (Jackson references JDK-only classes) and keep rules for the
  reflection-instantiated plugin class and its `@Command` methods.
- Signed with the local debug keystore (same key as debug builds,
  so updates preserve app data) → `Madify-Tauri.apk`, **9.79 MB**
  vs 279 MB debug (`Madify-Tauri-debug.apk` kept alongside).
- Verified on the emulator: release launches, history/bookmarks/
  downloads data survived the debug→release reinstall, and the
  native plugin still opens `BrowserActivity` under R8.

## Step 12 (done): renamed to Simorgh + UI polish

- Display name is now **Simorgh** everywhere user-visible:
  Tauri product/window title, Android launcher label, home page,
  and the Rust `app_info` name. Internal identifiers (bundle id,
  Android namespace, crate names) intentionally unchanged so
  installs/data carry over. Release APK: `Simorgh.apk`.
- UI/UX: labeled toolbar buttons (icon + caption),
  bookmark shortcuts grid on the home page (click opens the
  page), status pill, panel/toolbar separators, theme-aware
  borders. Verified on the emulator: title/H1 "Simorgh",
  shortcuts render from persisted bookmarks, and tapping one
  opens `BrowserActivity`.

## Step 13 (done): Simorgh artwork + icon set

- Generated Simorgh artwork: a flat emblem (flaming bird with
  flowing tail feathers on charcoal) as the app icon — exported
  as RGBA PNG for Tauri, rebuilt `icon.ico`, and resized into
  every Android launcher mipmap (background set to `#171114`).
- A wide Simorgh-over-volcano painting is the home hero image
  (replacing the SVG volcano); the hour-based SVG sky logic was
  retired with it.
- All unicode/emoji glyphs in the chrome replaced with inline
  stroke SVG icons (back, history, home, lock, flame, download,
  plus, tabs, star, shield, sliders, menu).
- Verified on the emulator with the release APK: hero loads
  (1200x678), 12 SVG icons present, shortcuts render.

## Step 14 (done): Brave-style UI/UX

- Brave-like layout: address bar with a Shields button (badge =
  blocked attempts), bottom toolbar Back/Forward/Home/New/Tabs/
  Menu, and the overflow menu holding History, Bookmarks,
  Downloads, New private tab, Ember tab, Download this page,
  and Settings.
- Home page follows Brave: big search box under the hero,
  stat cards (ads blocked / pages visited / downloads, all from
  persisted Rust state), then the shortcuts grid.
- Rust gained a persisted `blockedAttempts` counter, incremented
  whenever `open_page` rejects an ad/tracker host; the Shields
  badge and stat card read it back through `get_settings`.
- Verified on the emulator: toolbar labels, menu open/close,
  private tab raising the Tabs badge to 1, a blocked navigation
  from the address bar bumping badge + stat to 3, and the home
  search opening the native browser.

## Step 15 (done): Brave-style chrome inside web pages

- `BrowserActivity` (the native page view) was rebuilt to look
  like Brave mobile: a top bar with a rounded omnibox pill
  (lock icon + address field), a tab-count button and the
  overflow menu; a thin orange loading-progress bar under it;
  and a bottom bar with Back / Forward / Home / Reload / Close.
- The overflow menu offers Reload page, Share page (system
  chooser), and Back to Simorgh home.
- Verified on the emulator: omnibox spans most of the width
  below the status bar showing the loaded URL, bottom-bar
  buttons sit above the navigation bar, the menu lists its
  three items, and Back returns to the shell.

## Step 16 (done): blocklist owned by Rust, Kotlin thinned

- The ad blocklist now lives in exactly one place — the Rust
  plugin crate (`BLOCKED_SUFFIXES`). The app's navigation guard
  uses it from there, and `open_browser` passes it to Android
  via intent extra; `BrowserActivity` carries no list of its
  own and only applies what Rust sent.
- The Kotlin side is now a thin host (view construction +
  WebView listeners), which Android requires: Activities and
  the system WebView are only reachable from native code —
  Tauri's own `WryActivity` is Kotlin for the same reason.
  Verified: subresource script from doubleclick.net still
  loads empty with the Rust-supplied list.

## Step 16 (done): vector icons in the page chrome

- The glyphs (arrows, ⌘, ↻, emoji lock) were replaced with
  Android vector drawables matching the shell's SVG set:
  lock, back, forward, home, reload, close, and overflow dots,
  rendered as tinted `ImageView`s with ripple backgrounds and
  content descriptions. (First attempt crashed: passing an
  *attribute* id to `getDrawable`; resolved via the theme's
  styled attributes instead.)
- Verified on the emulator: omnibox lock is an `ImageView`
  ("Secure connection"), bottom bar buttons expose
  Back/Forward/Home/Reload/Close content descriptions, the
  overflow menu still lists its three items, and Back returns
  to the shell.

## Step 17 (done): Motmaenbash scam database, always read at startup

- Every launch, Rust fetches
  `motmaenbash-data/malicious-data.json` from GitHub in the
  background (cached copy loads instantly for offline starts,
  then is replaced). The database is Safe-Browsing-style
  SHA-256 hash groups, not plaintext domains: group 0 is
  flagged URLs with `match` 1 = domain hash, 2 = specific-URL
  hash, plus threat `type` (1 phishing, 2 scam, 3 ponzi) and
  alert `level`. `-`-prefixed hashes are deletions.
- Checking mirrors the official app exactly (`isUrlFlagged`):
  strip scheme/`www.`, lowercase, cut query/fragment, compare
  sha256(last-two-labels domain) then sha256(cleaned URL).
  A hit in `open_page` blocks the navigation with the threat
  type and counts toward the Shields badge.
- Settings gained a persisted **Scam protection** toggle and a
  live status line (`database: N entries`, updated by a Rust
  `scam-db-updated` event after the startup fetch).
- Verified: 4 Rust unit tests pass (domain/specific-URL
  matching, query stripping, delete-prefix parsing); on the
  emulator the settings read `scamOn=true entries=301`, the
  toggle flips and persists, and the status line auto-updates
  to `database: 301 entries` when the fetch lands.

## Step 18 (done): Persian UI (Vazirmatn, RTL) — English default

- `language` persisted in Rust (`en` default, `fa` optional).
  The shell dictionary covers all chrome strings; toggling in
  Settings flips `lang`/`dir`, swaps every label, and renders
  numbers with Persian digits. Persian uses the bundled
  Vazirmatn font (Regular/Bold in `src/fonts/`); English keeps
  the system font.
- Also merged here: bookmarks + history inside the native
  `BrowserActivity` (star toggle in the top bar, History/
  Bookmarks entries in its overflow menu). The activity reads
  and writes the same JSON store as Rust, with URL keys
  normalized (trailing-slash-insensitive), and Rust reloads
  the store whenever the shell window regains focus.
- Verified on the emulator: default `en`/LTR, switching to
  `fa` gives RTL + Vazirmatn computed font + Persian labels
  and digits (۱۰), language persists across restart, switching
  back restores English; starring a page in `BrowserActivity`
  lands in the shell's bookmark list.

## Step 19 (done): usable as the default browser

- `MainActivity` declares a `VIEW`/`BROWSABLE` intent filter for
  http/https (with `DEFAULT`), making the app eligible for the
  Android `ROLE_BROWSER` system role.
- Settings gained a **Default browser** row: it checks role
  status on load and, on tap, shows the system role dialog via
  the native plugin (`requestDefaultBrowser`, check-only mode
  for the status read).
- Incoming links open in `BrowserActivity` both cold
  (plugin `load()` handles the launching intent) and warm
  (`onNewIntent`), reusing the last ad-block/desktop flags.
- Verified on the emulator: role holder became
  `com.madriztra.madify.tauri`; a bare `ACTION_VIEW` intent
  (cold and warm) opened the page in `BrowserActivity`.

## Step 20 (done): address autocomplete everywhere

- Rust `suggest_addresses(query)`: bookmarks, then history,
  then 30 well-known sites (single list in the plugin crate,
  also sent to Android). Ranked by host-prefix match, then
  source; deduplicated by normalized URL. Unit-tested.
- Shell: dropdown under both the address bar and the home
  search box — typing, arrow keys, Enter to accept, Esc/outside
  click to dismiss.
- `BrowserActivity`: the omnibox is an `AutoCompleteTextView`
  fed from the same store file (bookmarks/history) plus the
  Rust-supplied popular list, with a custom filter that
  matches on host (the platform filter only matches from the
  start of the full URL string).
- Verified on the emulator: "goo" → Google, "exam" → the
  visited Example Domain entries, "you" → YouTube, and in the
  native activity "git" + DPAD_DOWN/Enter loaded github.com.

## Roadmap (next small steps)
3. Page loading: decide how external URLs render inside a Tauri shell
   (the frontend itself lives in a WebView — navigating it away loses
   the chrome; likely a second WebView window per tab or a native
   Android WebView plugin). This is the key architectural step.
4. Browser state in Rust: tabs, history, bookmarks (SQLite via rusqlite).
5. Downloads via Tauri plugins / DownloadManager; ad-block interception.
6. Ember/private tabs, settings, themes — port from the Kotlin version.

## Build (desktop)

```bat
cargo build --manifest-path src-tauri\Cargo.toml
cargo tauri dev        (once tauri-cli is installed)
```
