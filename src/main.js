// Madify (Tauri/Rust) frontend — a thin view over Rust commands.
// Browser logic (URL rules, sky colors, tab registry, history,
// bookmarks) lives in src-tauri/src/lib.rs; this file only renders
// and forwards events.

const appInfoEl = document.getElementById("app-info");
const starBtn = document.getElementById("star-btn");
const invoke = (cmd, args) => window.__TAURI__.core.invoke(cmd, args);

// --- i18n: English is the default; Persian (fa) uses Vazirmatn + RTL -------
const STR = {
  en: {
    addressPh: "Search or enter address",
    homeSearchPh: "Search or type a URL",
    tagline: "Lightweight browsing, still just getting started.",
    statBlocked: "Ads blocked",
    statHistory: "Pages visited",
    statDownloads: "Downloads",
    shortcuts: "Shortcuts",
    starHint: "Star a page to pin it here.",
    history: "History",
    bookmarks: "Bookmarks",
    downloads: "Downloads",
    newPrivate: "New private tab",
    emberTab: "Ember tab (5 min)",
    downloadPage: "Download this page",
    settings: "Settings",
    back: "Back",
    forward: "Forward",
    home: "Home",
    newTab: "New tab",
    tabs: "Tabs",
    menu: "Menu",
    theme: "Theme",
    desktopSite: "Desktop site",
    adblock: "Ad-block",
    scamProtection: "Scam protection",
    saved: "Saved",
    language: "Language",
    defaultBrowser: "Default browser",
    setDefault: "Set as default",
    defSetShort: "Default ✓",
    defSet: "Simorgh is your default browser",
    defPrompt: "Choose Simorgh in the system dialog",
    navigate: "navigate →",
    downloaded: "downloaded",
    bytes: "bytes",
    downloading: "downloading",
    downloadFailed: "download failed",
    bookmarked: "bookmarked ★",
    bookmarkRemoved: "bookmark removed",
    openPageFirst: "Open a page first, then star it",
    privateTab: "private tab",
    burnsIn5Min: "burns in 5 min",
    adblockOn: "ad-block on",
    adblockOff: "ad-block off",
    scamOn: "scam protection on",
    scamOff: "scam protection off",
    desktopOn: "desktop site on",
    desktopOff: "desktop site off",
    bridgeUnavailable: "Rust bridge unavailable (browser preview)",
    databaseEntries: "database: {n} entries",
    loadingDatabase: "database: loading…",
    tabOpen: "tab open",
    tabsOpened: "tabs open",
    noHistory: "No history yet.",
    noBookmarks: "No bookmarks yet. Star a page to save it.",
    noDownloads: "Nothing downloaded yet.",
    noTabs: "No tabs open. Use + for a new tab.",
    privateTabKind: "Private tab",
    tabKind: "Tab",
    burnsAt: "burns",
  },
  fa: {
    addressPh: "جستجو یا وارد کردن آدرس",
    homeSearchPh: "جستجو یا آدرس سایت را بنویسید",
    tagline: "مرور سبک وب؛ همچنان در حال پیشرفت.",
    statBlocked: "تبلیغات مسدودشده",
    statHistory: "صفحات دیده‌شده",
    statDownloads: "دانلودها",
    shortcuts: "میانبرها",
    starHint: "صفحه‌ای را ستاره بزنید تا اینجا سنجاق شود.",
    history: "تاریخچه",
    bookmarks: "نشانک‌ها",
    downloads: "دانلودها",
    newPrivate: "تب خصوصی جدید",
    emberTab: "تب Ember (۵ دقیقه)",
    downloadPage: "دانلود این صفحه",
    settings: "تنظیمات",
    back: "برگشت",
    forward: "جلو",
    home: "خانه",
    newTab: "تب جدید",
    tabs: "تب‌ها",
    menu: "منو",
    theme: "پوسته",
    desktopSite: "حالت دسکتاپ",
    adblock: "مسدودسازی تبلیغات",
    scamProtection: "حفاظت در برابر کلاهبرداری",
    saved: "ذخیره‌شده‌ها",
    language: "زبان",
    defaultBrowser: "مرورگر پیش‌فرض",
    setDefault: "تنظیم به‌عنوان پیش‌فرض",
    defSetShort: "پیش‌فرض ✓",
    defSet: "سیمرغ مرورگر پیش‌فرض شماست",
    defPrompt: "سیمرغ را در پنجره سیستمی انتخاب کنید",
    navigate: "برو به",
    downloaded: "دانلود شد",
    bytes: "بایت",
    downloading: "در حال دانلود",
    downloadFailed: "دانلود ناموفق بود",
    bookmarked: "نشانک شد ★",
    bookmarkRemoved: "نشانک حذف شد",
    openPageFirst: "اول یک صفحه باز کنید، بعد ستاره بزنید",
    privateTab: "تب خصوصی",
    burnsIn5Min: "در ۵ دقیقه می‌سوزد",
    adblockOn: "مسدودسازی تبلیغات روشن است",
    adblockOff: "مسدودسازی تبلیغات خاموش است",
    scamOn: "حفاظت در برابر کلاهبرداری روشن است",
    scamOff: "حفاظت در برابر کلاهبرداری خاموش است",
    desktopOn: "حالت دسکتاپ روشن است",
    desktopOff: "حالت دسکتاپ خاموش است",
    bridgeUnavailable: "پل Rust در دسترس نیست (پیش‌نمایش مرورگر)",
    databaseEntries: "دیتابیس: {n} مورد",
    loadingDatabase: "دیتابیس: در حال بارگیری…",
    tabOpen: "تب باز است",
    tabsOpened: "تب باز است",
    noHistory: "هنوز تاریخچه‌ای نیست.",
    noBookmarks: "هنوز نشانکی نیست. صفحه‌ای را ستاره بزنید تا ذخیره شود.",
    noDownloads: "هنوز چیزی دانلود نشده است.",
    noTabs: "تب بازی نیست. با + تب جدید بسازید.",
    privateTabKind: "تب خصوصی",
    tabKind: "تب",
    burnsAt: "سوختن در",
  },
};

let lang = "en";
const t = (key) => (STR[lang] && STR[lang][key]) || STR.en[key] || key;
const num = (n) =>
  lang === "fa" ? String(n).replace(/\d/g, (d) => "۰۱۲۳۴۵۶۷۸۹"[d]) : String(n);

function applyLanguage(next) {
  lang = next === "fa" ? "fa" : "en";
  document.documentElement.lang = lang;
  document.documentElement.dir = lang === "fa" ? "rtl" : "ltr";
  document.body.setAttribute("lang", lang);
  document.querySelectorAll("[data-i18n]").forEach((el) => {
    el.textContent = t(el.dataset.i18n);
  });
  document.querySelectorAll("[data-i18n-ph]").forEach((el) => {
    el.placeholder = t(el.dataset.i18nPh);
  });
  document.getElementById("lang-en")?.classList.toggle("active", lang === "en");
  document.getElementById("lang-fa")?.classList.toggle("active", lang === "fa");
  renderAdblockBtn();
  const setDefaultBtn = document.getElementById("set-default-btn");
  if (setDefaultBtn && typeof defaultHeld !== "undefined") {
    setDefaultBtn.textContent = defaultHeld ? t("defSetShort") : t("setDefault");
  }
  refreshStats();
}

let currentUrl = "";
let bookmarkedUrls = new Set();

const tabsBadge = document.getElementById("tabs-badge");

function updateTabsBadge(n) {
  tabsBadge.hidden = n === 0;
  tabsBadge.textContent = num(n);
}

function showTabs(tabs) {
  const n = Array.isArray(tabs) ? tabs.length : 0;
  updateTabsBadge(n);
  appInfoEl.textContent = `${num(n)} ${n === 1 ? t("tabOpen") : t("tabsOpened")} (Rust state)`;
}

async function refreshStar() {
  starBtn.classList.toggle("starred", bookmarkedUrls.has(currentUrl));
}

let adblockEnabled = true;
let blockedAttempts = 0;
const adblockBtn = document.getElementById("shields-btn");
const shieldsBadge = document.getElementById("shields-badge");
const adblockToggle = document.getElementById("adblock-toggle");
const desktopToggle = document.getElementById("desktop-toggle");

function renderAdblockBtn() {
  adblockBtn.style.color = adblockEnabled ? "var(--accent)" : "var(--muted)";
  adblockBtn.title = adblockEnabled ? "Shields on — ad-block active" : "Shields off";
  adblockToggle.textContent = adblockEnabled ? "On" : "Off";
  shieldsBadge.hidden = blockedAttempts === 0;
  shieldsBadge.textContent = num(blockedAttempts);
}

adblockBtn.addEventListener("click", async () => {
  try {
    const settings = await invoke("set_adblock_enabled", { enabled: !adblockEnabled });
    adblockEnabled = settings.adblockEnabled;
    renderAdblockBtn();
    appInfoEl.textContent = t(adblockEnabled ? "adblockOn" : "adblockOff");
  } catch (err) { /* preview */ }
});

// --- Settings panel + themes (persisted in Rust) ---------------------------

const THEMES = [
  { id: "madify", label: "Madify" },
  { id: "neon", label: "Neon" },
  { id: "ocean", label: "Ocean" },
  { id: "amoled", label: "AMOLED" },
  { id: "sunset", label: "Sunset" },
  { id: "light", label: "Light" },
];
let currentTheme = "madify";
let desktopMode = false;

const themeList = document.getElementById("theme-list");
for (const theme of THEMES) {
  const btn = document.createElement("button");
  btn.className = "theme-btn";
  btn.dataset.themeId = theme.id;
  btn.textContent = theme.label;
  btn.addEventListener("click", async () => {
    try {
      const settings = await invoke("set_theme", { theme: theme.id });
      applySettings(settings);
      appInfoEl.textContent = `${t("theme")} ${settings.theme}`;
    } catch (err) { /* preview */ }
  });
  themeList.appendChild(btn);
}

let scamEnabled = true;
const scamToggle = document.getElementById("scam-toggle");
const scamStatus = document.getElementById("scam-status");

function applySettings(settings) {
  if (!settings) return;
  adblockEnabled = settings.adblockEnabled;
  blockedAttempts = settings.blockedAttempts || 0;
  scamEnabled = settings.scamProtectionEnabled !== false;
  scamToggle.textContent = scamEnabled ? "On" : "Off";
  scamStatus.textContent = settings.scamDbEntries > 0
    ? t("databaseEntries").replace("{n}", num(settings.scamDbEntries))
    : t("loadingDatabase");
  if ((settings.language || "en") !== lang) {
    applyLanguage(settings.language);
  }
  currentTheme = settings.theme || "madify";
  desktopMode = !!settings.desktopMode;
  document.body.dataset.theme = currentTheme;
  desktopToggle.textContent = desktopMode ? "On" : "Off";
  renderAdblockBtn();
  themeList.querySelectorAll(".theme-btn").forEach((b) => {
    b.classList.toggle("active", b.dataset.themeId === currentTheme);
  });
}

desktopToggle.addEventListener("click", async () => {
  try {
    const settings = await invoke("set_desktop_mode", { enabled: !desktopMode });
    applySettings(settings);
    appInfoEl.textContent = t(desktopMode ? "desktopOn" : "desktopOff");
  } catch (err) { /* preview */ }
});

adblockToggle.addEventListener("click", () => adblockBtn.click());

scamToggle.addEventListener("click", async () => {
  try {
    const settings = await invoke("set_scam_protection_enabled", { enabled: !scamEnabled });
    applySettings(settings);
    appInfoEl.textContent = t(scamEnabled ? "scamOn" : "scamOff");
  } catch (err) { /* preview */ }
});

// Settings is reached from the main menu (menu-settings, below).

function renderShortcuts(bookmarks) {
  const wrap = document.getElementById("shortcuts");
  const hint = document.getElementById("home-hint");
  wrap.innerHTML = "";
  hint.style.display = bookmarks.length ? "none" : "";
  for (const b of bookmarks.slice(0, 8)) {
    const tile = document.createElement("button");
    tile.className = "shortcut";
    let host = b.url;
    try { host = new URL(b.url).hostname; } catch (e) { /* keep raw */ }
    const initial = document.createElement("span");
    initial.className = "initial";
    initial.textContent = (host.replace(/^www\./, "")[0] || "S").toUpperCase();
    const label = document.createElement("span");
    label.className = "sc-title";
    label.textContent = b.title || host;
    tile.append(initial, label);
    tile.addEventListener("click", () => openUrlFromRow(b.url));
    wrap.append(tile);
  }
}

async function showAppInfo() {
  try {
    const info = await invoke("app_info");
    appInfoEl.textContent =
      `${info.name} ${info.version} · ${info.engine} · ${info.os}/${info.arch}`;
    const bookmarks = await invoke("list_bookmarks") ;
    bookmarkedUrls = new Set(bookmarks.map((b) => b.url));
    renderShortcuts(bookmarks);
    const settings = await invoke("get_settings");
    applySettings(settings);
    try {
      defaultHeld = await invoke("request_default_browser", { checkOnly: true });
      renderDefaultBtn();
    } catch (err) { /* desktop */ }
    updateTabsBadge((await invoke("list_tabs")).length);
    await refreshStats();
  } catch (err) {
    appInfoEl.textContent = t("bridgeUnavailable");
  }
}

async function navigateFromInput(value) {
  try {
    const url = await invoke("normalize_url", { input: value });
    currentUrl = url;
    document.getElementById("address").value = url;
    const history = await invoke("add_history", { title: url, url, isPrivate: false });
    try {
      const opened = await invoke("open_page", { url });
      appInfoEl.textContent = `${t("navigate")} ${url} · ${t("history")} ${num(history.length)} · page ${opened}`;
    } catch (err) {
      appInfoEl.textContent = `${err} · ${t("history")} ${num(history.length)}`;
      await refreshStats();
    }
    refreshStar();
    refreshStats();
  } catch (err) {
    appInfoEl.textContent = t("bridgeUnavailable");
  }
}

document.getElementById("address").addEventListener("keydown", (e) => {
  if (e.key === "Enter" && !addressAC.chooseSelected()) {
    navigateFromInput(e.target.value);
  }
});

document.getElementById("home-search").addEventListener("keydown", (e) => {
  if (e.key === "Enter" && !homeAC.chooseSelected()) {
    navigateFromInput(e.target.value);
  }
});

async function refreshStats() {
  try {
    applySettings(await invoke("get_settings"));
    const [history, downloads] = await Promise.all([
      invoke("list_history"),
      invoke("list_downloads"),
    ]);
    document.getElementById("stat-history").textContent = num(history.length);
    document.getElementById("stat-downloads").textContent = num(downloads.length);
    document.getElementById("stat-blocked").textContent = num(blockedAttempts);
  } catch (err) { /* preview */ }
}

starBtn.addEventListener("click", async () => {
  if (!currentUrl) {
    appInfoEl.textContent = t("openPageFirst");
    return;
  }
  try {
    let bookmarks;
    if (bookmarkedUrls.has(currentUrl)) {
      bookmarks = await invoke("delete_bookmark", { url: currentUrl });
      appInfoEl.textContent = `${t("bookmarkRemoved")} · ${t("bookmarks")} ${num(bookmarks.length)}`;
    } else {
      bookmarks = await invoke("add_bookmark", { title: currentUrl, url: currentUrl });
      appInfoEl.textContent = `${t("bookmarked")} · ${t("bookmarks")} ${num(bookmarks.length)}`;
    }
    bookmarkedUrls = new Set(bookmarks.map((b) => b.url));
    renderShortcuts(bookmarks);
    refreshStar();
  } catch (err) { /* preview */ }
});

// History button now opens the history panel (below).

document.getElementById("menu-download").addEventListener("click", async () => {
  document.getElementById("menu-panel").hidden = true;
  try {
    const input = document.getElementById("address").value;
    const url = currentUrl || (await invoke("normalize_url", { input }));
    appInfoEl.textContent = `${t("downloading")} ${url} …`;
    const entry = await invoke("download_url", { url });
    currentUrl = url;
    appInfoEl.textContent = `${t("downloaded")} ${entry.fileName} (${num(entry.size)} ${t("bytes")})`;
    refreshStats();
  } catch (err) {
    appInfoEl.textContent = `${t("downloadFailed")}: ${err}`;
  }
});

document.getElementById("menu-private").addEventListener("click", async () => {
  document.getElementById("menu-panel").hidden = true;
  try {
    const tabs = await invoke("create_tab", { isPrivate: true });
    updateTabsBadge(tabs.length);
    appInfoEl.textContent = `${t("privateTab")} · ${t("tabs")} ${num(tabs.length)} (Rust state)`;
  } catch (err) { /* preview */ }
});

document.getElementById("menu-ember").addEventListener("click", async () => {
  document.getElementById("menu-panel").hidden = true;
  try {
    const tabs = await invoke("create_ember_tab", { seconds: 300 });
    updateTabsBadge(tabs.length);
    appInfoEl.textContent = `${t("emberTab")} · ${t("burnsIn5Min")} · ${t("tabs")} ${num(tabs.length)}`;
  } catch (err) { /* preview */ }
});

document.getElementById("new-tab-btn").addEventListener("click", async () => {
  try {
    showTabs(await invoke("create_tab", { isPrivate: false }));
  } catch (err) { /* preview */ }
});

// Tabs button now opens the tabs panel (below).

// --- List panel: history / bookmarks / tabs / downloads from Rust ---------

const listPanel = document.getElementById("list-panel");
const listTitle = document.getElementById("list-title");
const listBody = document.getElementById("list-body");

document.getElementById("list-close").addEventListener("click", () => {
  listPanel.hidden = true;
});

document.getElementById("home-btn").addEventListener("click", () => {
  listPanel.hidden = true;
  menuPanel.hidden = true;
  document.getElementById("settings-panel").hidden = true;
  document.getElementById("home").scrollTo({ top: 0, behavior: "smooth" });
});

document.getElementById("back-btn").addEventListener("click", () => {
  if (!menuPanel.hidden) {
    menuPanel.hidden = true;
  } else if (!listPanel.hidden) {
    listPanel.hidden = true;
  } else if (window.history.length > 1) {
    window.history.back();
  }
});

document.getElementById("forward-btn").addEventListener("click", () => {
  window.history.forward();
});

const menuPanel = document.getElementById("menu-panel");

function openList(title) {
  listTitle.textContent = title;
  listBody.innerHTML = "";
  listPanel.hidden = false;
  menuPanel.hidden = true;
  document.getElementById("settings-panel").hidden = true;
}

function emptyRow(text) {
  const div = document.createElement("div");
  div.className = "list-empty";
  div.textContent = text;
  return div;
}

function makeRow(title, sub, onClick, closeLabel, onClose) {
  const row = document.createElement("div");
  row.className = "list-row";
  const main = document.createElement("span");
  main.className = "row-main";
  const t = document.createElement("span");
  t.className = "row-title";
  t.textContent = title;
  const s = document.createElement("span");
  s.className = "row-sub";
  s.textContent = sub;
  main.append(t, s);
  row.append(main);
  if (onClick) row.addEventListener("click", onClick);
  if (closeLabel) {
    const close = document.createElement("button");
    close.className = "icon-btn";
    close.setAttribute("aria-label", closeLabel);
    close.textContent = "\u00d7";
    close.addEventListener("click", (e) => {
      e.stopPropagation();
      onClose && onClose();
    });
    row.append(close);
  }
  return row;
}

async function openUrlFromRow(url) {
  try {
    currentUrl = url;
    await invoke("open_page", { url });
  } catch (err) {
    appInfoEl.textContent = `${err}`;
  }
}

async function showHistory() {
  openList(t("history"));
  try {
    const history = await invoke("list_history");
    if (!history.length) listBody.append(emptyRow(t("noHistory")));
    for (const entry of history) {
      listBody.append(makeRow(entry.title, entry.url, () => openUrlFromRow(entry.url)));
    }
  } catch (err) { /* preview */ }
}

async function showBookmarks() {
  openList(t("bookmarks"));
  try {
    const bookmarks = await invoke("list_bookmarks");
    if (!bookmarks.length) listBody.append(emptyRow(t("noBookmarks")));
    for (const b of bookmarks) {
      listBody.append(makeRow(b.title, b.url, () => openUrlFromRow(b.url)));
    }
  } catch (err) { /* preview */ }
}

async function showDownloads() {
  openList(t("downloads"));
  try {
    const downloads = await invoke("list_downloads");
    if (!downloads.length) listBody.append(emptyRow(t("noDownloads")));
    for (const d of downloads) {
      listBody.append(makeRow(d.fileName, `${d.url} · ${d.size} bytes`));
    }
  } catch (err) { /* preview */ }
}

async function showTabsPanel() {
  openList(t("tabs"));
  try {
    const tabs = await invoke("list_tabs");
    updateTabsBadge(tabs.length);
    if (!tabs.length) listBody.append(emptyRow(t("noTabs")));
    for (const tab of tabs) {
      const kind = tab.burnAt ? `Ember · ${t("burnsAt")} ${new Date(tab.burnAt * 1000).toLocaleTimeString()}`
        : tab.isPrivate ? t("privateTabKind") : t("tabKind");
      listBody.append(makeRow(kind, tab.id, null, "Close tab", async () => {
        await invoke("close_tab", { id: tab.id });
        showTabsPanel();
      }));
    }
  } catch (err) { /* preview */ }
}

document.getElementById("tabs-btn").addEventListener("click", showTabsPanel);
document.getElementById("open-bookmarks").addEventListener("click", showBookmarks);
document.getElementById("open-downloads").addEventListener("click", showDownloads);
document.getElementById("menu-history").addEventListener("click", showHistory);
document.getElementById("menu-bookmarks").addEventListener("click", showBookmarks);
document.getElementById("menu-downloads").addEventListener("click", showDownloads);
document.getElementById("menu-settings").addEventListener("click", () => {
  menuPanel.hidden = true;
  listPanel.hidden = true;
  const panel = document.getElementById("settings-panel");
  panel.hidden = !panel.hidden;
});
document.getElementById("menu-btn").addEventListener("click", () => {
  menuPanel.hidden = !menuPanel.hidden;
  if (!menuPanel.hidden) {
    listPanel.hidden = true;
    document.getElementById("settings-panel").hidden = true;
  }
});

// --- Autocomplete: bookmarks + history + popular sites (Rust ranks) -------

function attachAutocomplete(inputId, listId) {
  const input = document.getElementById(inputId);
  const listEl = document.getElementById(listId);
  let items = [];
  let active = -1;
  let timer = null;

  function hide() {
    listEl.hidden = true;
    active = -1;
  }

  function render() {
    listEl.innerHTML = "";
    if (!items.length) {
      hide();
      return;
    }
    listEl.hidden = false;
    items.forEach((s, i) => {
      const row = document.createElement("button");
      row.type = "button";
      row.className = "ac-item" + (i === active ? " active" : "");
      const title = document.createElement("span");
      title.className = "ac-title";
      title.textContent = s.title || s.url;
      const url = document.createElement("span");
      url.className = "ac-url";
      url.textContent = s.url;
      row.append(title, url);
      row.addEventListener("mousedown", (e) => {
        e.preventDefault();
        choose(i);
      });
      listEl.append(row);
    });
  }

  async function refresh() {
    try {
      items = await invoke("suggest_addresses", { query: input.value.trim() });
    } catch (err) {
      items = [];
    }
    active = -1;
    render();
  }

  function choose(i) {
    const s = items[i];
    if (!s) return;
    input.value = s.url;
    hide();
    navigateFromInput(s.url);
  }

  input.addEventListener("input", () => {
    clearTimeout(timer);
    timer = setTimeout(refresh, 120);
  });
  input.addEventListener("focus", () => {
    refresh();
  });
  input.addEventListener("keydown", (e) => {
    if (e.key === "ArrowDown" && items.length) {
      e.preventDefault();
      active = (active + 1) % items.length;
      render();
    } else if (e.key === "ArrowUp" && items.length) {
      e.preventDefault();
      active = (active - 1 + items.length) % items.length;
      render();
    } else if (e.key === "Escape") {
      hide();
    }
  });
  document.addEventListener("click", (e) => {
    if (!input.parentElement.contains(e.target)) hide();
  });

  return {
    chooseSelected() {
      if (active >= 0 && items[active]) {
        choose(active);
        return true;
      }
      return false;
    },
  };
}

const addressAC = attachAutocomplete("address", "address-suggestions");
const homeAC = attachAutocomplete("home-search", "home-suggestions");

showAppInfo();

const setDefaultBtn = document.getElementById("set-default-btn");
let defaultHeld = false;

function renderDefaultBtn() {
  setDefaultBtn.textContent = defaultHeld ? t("defSetShort") : t("setDefault");
  setDefaultBtn.classList.toggle("active", defaultHeld);
}

setDefaultBtn.addEventListener("click", async () => {
  try {
    defaultHeld = await invoke("request_default_browser", { checkOnly: false });
    renderDefaultBtn();
    appInfoEl.textContent = t(defaultHeld ? "defSet" : "defPrompt");
  } catch (err) { /* desktop / unsupported */ }
});

document.getElementById("lang-en").addEventListener("click", async () => {
  try {
    applySettings(await invoke("set_language", { lang: "en" }));
  } catch (err) { /* preview */ }
});

document.getElementById("lang-fa").addEventListener("click", async () => {
  try {
    applySettings(await invoke("set_language", { lang: "fa" }));
  } catch (err) { /* preview */ }
});

// Rust emits this when the startup scam-DB refresh finishes.
try {
  window.__TAURI__.event.listen("scam-db-updated", (event) => {
    scamStatus.textContent = t("databaseEntries").replace("{n}", num(event.payload));
  });
} catch (err) { /* preview */ }
