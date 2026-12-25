package com.madriztra.madifywebview

import android.app.Activity
import android.app.AlertDialog
import android.app.DownloadManager
import android.graphics.Color
import android.graphics.drawable.GradientDrawable
import android.net.Uri
import android.os.Bundle
import android.os.Environment
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.inputmethod.EditorInfo
import android.webkit.CookieManager
import android.webkit.URLUtil
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import android.content.res.ColorStateList
import android.widget.ArrayAdapter
import android.widget.AutoCompleteTextView
import android.widget.Filter
import android.widget.EditText
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.PopupMenu
import android.widget.ProgressBar
import android.widget.TextView
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.updatePadding
import org.json.JSONArray
import org.json.JSONObject
import java.io.ByteArrayInputStream
import java.io.File
import java.net.URI

/**
 * Native browser activity, Brave-style chrome:
 * - top bar: omnibox pill (lock + address), tab-count button, overflow menu
 * - thin loading progress bar under the omnibox
 * - bottom bar: back / forward / home / reload / close
 * Home/Close finish back to the Tauri shell activity underneath.
 */
class BrowserActivity : Activity() {

    companion object {
        const val EXTRA_URL = "madify.url"
        const val EXTRA_ADBLOCK = "madify.adblockEnabled"
        const val EXTRA_DESKTOP = "madify.desktopEnabled"
        const val EXTRA_POPULAR = "madify.popularSites"
        const val EXTRA_BLOCKED = "madify.blockedSuffixes"

        const val DESKTOP_USER_AGENT =
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 " +
                "(KHTML, like Gecko) Chrome/120.0 Safari/537.36"

        // The blocklist itself is owned by Rust (single source of
        // truth in the plugin crate) and arrives via intent extra;
        // this activity only applies it in shouldInterceptRequest.
        fun isBlocked(url: String, suffixes: Set<String>): Boolean {
            val host = try {
                URI(url).host?.lowercase()
            } catch (_: Exception) {
                null
            } ?: return false
            return suffixes.any { suffix ->
                host == suffix || host.endsWith(".$suffix")
            }
        }
    }

    private var adblockEnabled: Boolean = true
    private var blockedSuffixes: Set<String> = emptySet()
    private lateinit var webView: WebView
    private lateinit var addressField: AutoCompleteTextView
    private lateinit var progressBar: ProgressBar
    private lateinit var starButton: ImageView
    // Master suggestion list; the adapter holds its own copy so
    // filtering never destroys the source data.
    private val allSuggestions = mutableListOf<String>()
    private lateinit var suggestionsAdapter: ArrayAdapter<String>
    private var popularUrls: List<String> = emptyList()

    private fun dp(value: Float): Int =
        (value * resources.displayMetrics.density).toInt()

    private fun pillBackground(): GradientDrawable = GradientDrawable().apply {
        shape = GradientDrawable.RECTANGLE
        cornerRadius = dp(999f).toFloat()
        setColor(Color.parseColor("#2B2724"))
        setStroke(dp(1f), Color.parseColor("#3D3833"))
    }

    private fun outlineBoxBackground(): GradientDrawable = GradientDrawable().apply {
        shape = GradientDrawable.RECTANGLE
        cornerRadius = dp(8f).toFloat()
        setColor(Color.TRANSPARENT)
        setStroke(dp(1.5f), Color.parseColor("#F5F1EC"))
    }

    private fun rippleBackground(): android.graphics.drawable.Drawable? {
        val typed = theme.obtainStyledAttributes(
            intArrayOf(android.R.attr.selectableItemBackgroundBorderless)
        )
        val drawable = typed.getDrawable(0)
        typed.recycle()
        return drawable
    }

    private fun navIcon(
        resId: Int,
        color: String,
        description: String,
        onClick: () -> Unit,
    ): ImageView =
        ImageView(this).apply {
            setImageResource(resId)
            imageTintList = ColorStateList.valueOf(Color.parseColor(color))
            contentDescription = description
            scaleType = ImageView.ScaleType.CENTER_INSIDE
            setPadding(dp(14f), dp(12f), dp(14f), dp(12f))
            background = rippleBackground()
            isClickable = true
            isFocusable = false
            layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
            setOnClickListener { onClick() }
        }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(Color.parseColor("#171512"))
        }

        adblockEnabled = intent.getBooleanExtra(EXTRA_ADBLOCK, true)
        blockedSuffixes = intent.getStringExtra(EXTRA_BLOCKED)
            ?.split(",")
            ?.map { it.trim() }
            ?.filter { it.isNotEmpty() }
            ?.toSet()
            ?: emptySet()

        // --- Top bar (Brave style) -------------------------------------
        val topBar = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setBackgroundColor(Color.parseColor("#201D1A"))
            setPadding(dp(10f), dp(8f), dp(10f), dp(8f))
        }

        val omnibox = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            background = pillBackground()
            setPadding(dp(14f), dp(2f), dp(6f), dp(2f))
            layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        }

        val lockIcon = ImageView(this).apply {
            setImageResource(R.drawable.ic_lock)
            imageTintList = ColorStateList.valueOf(Color.parseColor("#A79C93"))
            contentDescription = "Secure connection"
            layoutParams = LinearLayout.LayoutParams(dp(18f), dp(18f)).apply {
                marginEnd = dp(8f)
            }
        }

        addressField = AutoCompleteTextView(this).apply {
            hint = "Search or enter address"
            setSingleLine(true)
            imeOptions = EditorInfo.IME_ACTION_GO
            textSize = 16f
            setTextColor(Color.parseColor("#F5F1EC"))
            setHintTextColor(Color.parseColor("#A79C93"))
            setBackgroundColor(Color.TRANSPARENT)
            setPadding(dp(2f), dp(10f), dp(6f), dp(10f))
            layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        }

        omnibox.addView(lockIcon)
        omnibox.addView(addressField)

        starButton = ImageView(this).apply {
            setImageResource(R.drawable.ic_star)
            contentDescription = "Bookmark"
            scaleType = ImageView.ScaleType.CENTER_INSIDE
            setPadding(dp(12f), dp(10f), dp(12f), dp(10f))
            background = rippleBackground()
            isClickable = true
            isFocusable = false
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT,
                ViewGroup.LayoutParams.WRAP_CONTENT,
            )
            setOnClickListener { toggleBookmark() }
        }

        val tabsBtn = TextView(this).apply {
            text = "1"
            textSize = 15f
            gravity = Gravity.CENTER
            setTextColor(Color.parseColor("#F5F1EC"))
            background = outlineBoxBackground()
            setPadding(dp(10f), dp(6f), dp(10f), dp(6f))
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT,
                ViewGroup.LayoutParams.WRAP_CONTENT,
            ).apply { marginStart = dp(10f) }
            isClickable = true
            isFocusable = false
            contentDescription = "Tabs"
            setOnClickListener { finish() }
        }

        val menuBtn = ImageView(this).apply {
            setImageResource(R.drawable.ic_more)
            imageTintList = ColorStateList.valueOf(Color.parseColor("#F5F1EC"))
            contentDescription = "Menu"
            scaleType = ImageView.ScaleType.CENTER_INSIDE
            setPadding(dp(10f), dp(8f), dp(6f), dp(8f))
            background = rippleBackground()
            isClickable = true
            isFocusable = false
            setOnClickListener { showOverflowMenu(it) }
        }

        topBar.addView(omnibox)
        topBar.addView(starButton)
        topBar.addView(tabsBtn)
        topBar.addView(menuBtn)

        // --- Loading progress (Brave-style thin bar) --------------------
        progressBar = ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal).apply {
            max = 100
            progress = 0
            visibility = View.GONE
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                dp(3f),
            )
            progressDrawable = GradientDrawable().apply {
                setColor(Color.parseColor("#FB542B"))
            }
        }

        // --- WebView -----------------------------------------------------
        webView = WebView(this).apply {
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f,
            )
            settings.javaScriptEnabled = true
            settings.domStorageEnabled = true
            if (intent.getBooleanExtra(EXTRA_DESKTOP, false)) {
                settings.userAgentString = DESKTOP_USER_AGENT
            }

            webChromeClient = object : WebChromeClient() {
                override fun onProgressChanged(view: WebView?, newProgress: Int) {
                    progressBar.progress = newProgress
                    progressBar.visibility =
                        if (newProgress >= 100) View.GONE else View.VISIBLE
                }
            }

            webViewClient = object : WebViewClient() {
                override fun onPageStarted(
                    view: WebView?,
                    url: String?,
                    favicon: android.graphics.Bitmap?,
                ) {
                    progressBar.visibility = View.VISIBLE
                    if (!url.isNullOrBlank() && !addressField.isFocused) {
                        addressField.setText(url)
                    }
                }

                override fun onPageFinished(view: WebView?, url: String?) {
                    progressBar.progress = 100
                    progressBar.visibility = View.GONE
                    if (!url.isNullOrBlank() && !addressField.isFocused) {
                        addressField.setText(url)
                    }
                    if (!url.isNullOrBlank()) {
                        recordHistory(url, view?.title ?: url)
                        updateStar()
                        refreshSuggestions()
                    }
                }

                override fun shouldInterceptRequest(
                    view: WebView?,
                    request: WebResourceRequest?
                ): WebResourceResponse? {
                    val url = request?.url?.toString() ?: return null
                    if (adblockEnabled && isBlocked(url, blockedSuffixes)) {
                        return WebResourceResponse(
                            "text/plain", "utf-8", ByteArrayInputStream(ByteArray(0))
                        )
                    }
                    return null
                }
            }

            setDownloadListener { url, userAgent, contentDisposition, mimeType, _ ->
                val fileName = URLUtil.guessFileName(url, contentDisposition, mimeType)
                val request = DownloadManager.Request(Uri.parse(url)).apply {
                    setTitle(fileName)
                    setMimeType(mimeType)
                    addRequestHeader("User-Agent", userAgent ?: "")
                    CookieManager.getInstance().getCookie(url)?.let { cookie ->
                        addRequestHeader("Cookie", cookie)
                    }
                    setNotificationVisibility(
                        DownloadManager.Request.VISIBILITY_VISIBLE_NOTIFY_COMPLETED
                    )
                    setDestinationInExternalPublicDir(Environment.DIRECTORY_DOWNLOADS, fileName)
                }
                try {
                    val id = (getSystemService(DOWNLOAD_SERVICE) as DownloadManager).enqueue(request)
                    android.util.Log.i("MadifyWebview", "download enqueued id=$id file=$fileName url=$url")
                } catch (ex: Exception) {
                    android.util.Log.e("MadifyWebview", "download failed url=$url", ex)
                }
            }
        }

        // --- Bottom bar (Brave style) -----------------------------------
        val bottomBar = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            setBackgroundColor(Color.parseColor("#201D1A"))
            setPadding(dp(6f), dp(4f), dp(6f), dp(4f))
        }
        bottomBar.background = GradientDrawable().apply {
            shape = GradientDrawable.RECTANGLE
            setColor(Color.parseColor("#201D1A"))
            setStroke(dp(1f), Color.parseColor("#3D3833"))
        }

        val backBtn = navIcon(R.drawable.ic_arrow_back, "#F5F1EC", "Back") {
            if (webView.canGoBack()) webView.goBack() else finish()
        }
        val forwardBtn = navIcon(R.drawable.ic_arrow_forward, "#F5F1EC", "Forward") {
            if (webView.canGoForward()) webView.goForward()
        }
        val homeBtn = navIcon(R.drawable.ic_home, "#FB542B", "Home") { finish() }
        val reloadBtn = navIcon(R.drawable.ic_reload, "#F5F1EC", "Reload") {
            webView.reload()
        }
        val closeBtn = navIcon(R.drawable.ic_close, "#F5F1EC", "Close") { finish() }

        bottomBar.addView(backBtn)
        bottomBar.addView(forwardBtn)
        bottomBar.addView(homeBtn)
        bottomBar.addView(reloadBtn)
        bottomBar.addView(closeBtn)

        root.addView(topBar)
        root.addView(progressBar)
        root.addView(webView)
        root.addView(bottomBar)
        setContentView(root)

        // Edge-to-edge: keep the top bar below the status bar and the
        // bottom bar clear of the navigation bar (gesture or 3-button).
        ViewCompat.setOnApplyWindowInsetsListener(root) { view, insets ->
            val bars = insets.getInsets(WindowInsetsCompat.Type.systemBars())
            view.updatePadding(top = bars.top, bottom = bars.bottom)
            insets
        }

        addressField.setOnEditorActionListener { _, actionId, _ ->
            if (actionId == EditorInfo.IME_ACTION_GO) {
                loadEntered()
                true
            } else {
                false
            }
        }

        popularUrls = intent.getStringExtra(EXTRA_POPULAR)
            ?.split("\n")
            ?.map { it.substringBefore("\t").trim() }
            ?.filter { it.isNotEmpty() }
            ?: emptyList()
        addressField.threshold = 1
        suggestionsAdapter = object : ArrayAdapter<String>(
            this, android.R.layout.simple_dropdown_item_1line, ArrayList<String>(),
        ) {
            override fun getFilter(): Filter = object : Filter() {
                override fun performFiltering(constraint: CharSequence?): FilterResults {
                    val q = constraint?.toString()?.lowercase() ?: ""
                    val results = mutableListOf<String>()
                    if (q.isEmpty()) {
                        results.addAll(allSuggestions)
                    } else {
                        for (u in allSuggestions) {
                            val host = u.lowercase()
                                .removePrefix("https://")
                                .removePrefix("http://")
                                .removePrefix("www.")
                            if (host.startsWith(q) || host.contains(q) || u.lowercase().contains(q)) {
                                results.add(u)
                            }
                        }
                    }
                    return FilterResults().apply {
                        count = results.size
                        values = results
                    }
                }

                override fun publishResults(
                    constraint: CharSequence?,
                    results: FilterResults?,
                ) {
                    @Suppress("UNCHECKED_CAST")
                    val filtered = results?.values as? List<String> ?: emptyList()
                    clear()
                    addAll(filtered)
                    if (filtered.isNotEmpty()) notifyDataSetChanged() else notifyDataSetInvalidated()
                }
            }
        }
        addressField.setAdapter(suggestionsAdapter)
        addressField.setOnItemClickListener { parent, _, position, _ ->
            val picked = parent.getItemAtPosition(position)
            if (picked is String) webView.loadUrl(picked)
        }
        refreshSuggestions()

        val url = intent.getStringExtra(EXTRA_URL)
        if (!url.isNullOrBlank()) {
            addressField.setText(url)
            webView.loadUrl(url)
        }
    }

    private fun showOverflowMenu(anchor: View) {
        val popup = PopupMenu(this, anchor)
        popup.menu.add(0, 4, 0, "History")
        popup.menu.add(0, 5, 0, "Bookmarks")
        popup.menu.add(0, 1, 0, "Reload page")
        popup.menu.add(0, 2, 0, "Share page")
        popup.menu.add(0, 3, 0, "Back to Simorgh home")
        popup.setOnMenuItemClickListener { item ->
            when (item.itemId) {
                1 -> webView.reload()
                2 -> shareCurrentPage()
                3 -> finish()
                4 -> showEntriesDialog("History", "history")
                5 -> showEntriesDialog("Bookmarks", "bookmarks")
            }
            true
        }
        popup.show()
    }

    private fun shareCurrentPage() {
        val url = webView.url ?: return
        val intent = android.content.Intent(android.content.Intent.ACTION_SEND).apply {
            type = "text/plain"
            putExtra(android.content.Intent.EXTRA_TEXT, url)
        }
        startActivity(android.content.Intent.createChooser(intent, "Share page"))
    }

    // --- Shared store (same JSON file the Rust shell uses) -------------

    private fun storeFile(): File {
        val candidates = listOf(
            File(filesDir.parentFile, "madify-store.json"),
            File(filesDir, "madify-store.json"),
        )
        return candidates.firstOrNull { it.exists() } ?: candidates[0]
    }

    private fun loadStore(): JSONObject? = try {
        JSONObject(storeFile().readText())
    } catch (_: Exception) {
        null
    }

    private fun saveStore(store: JSONObject) {
        try {
            storeFile().writeText(store.toString())
        } catch (_: Exception) {
            // Best effort; the shell reloads this file on focus.
        }
    }

    private fun arrayIn(store: JSONObject, key: String): JSONArray {
        if (!store.has(key) || store.isNull(key)) {
            store.put(key, JSONArray())
        }
        return store.getJSONArray(key)
    }

    private fun nextId(array: JSONArray): Long {
        var max = 0L
        for (i in 0 until array.length()) {
            val id = array.optJSONObject(i)?.optLong("id", 0) ?: 0
            if (id > max) max = id
        }
        return max + 1
    }

    // The shell stores URLs without a trailing slash; match that
    // here so the same page is not bookmarked twice.
    private fun storeKey(url: String): String = url.trimEnd('/')

    private fun isBookmarked(url: String): Boolean {
        val store = loadStore() ?: return false
        val bookmarks = arrayIn(store, "bookmarks")
        val key = storeKey(url)
        for (i in 0 until bookmarks.length()) {
            if (storeKey(bookmarks.optJSONObject(i)?.optString("url") ?: "") == key) return true
        }
        return false
    }

    private fun updateStar() {
        if (!::starButton.isInitialized) return
        val url = webView.url ?: ""
        starButton.setImageResource(
            if (isBookmarked(url)) R.drawable.ic_star_filled else R.drawable.ic_star
        )
    }

    private fun toggleBookmark() {
        val rawUrl = webView.url ?: return
        if (!rawUrl.startsWith("http")) return
        val url = storeKey(rawUrl)
        val store = loadStore() ?: return
        val bookmarks = arrayIn(store, "bookmarks")
        var found = -1
        for (i in 0 until bookmarks.length()) {
            if (storeKey(bookmarks.optJSONObject(i)?.optString("url") ?: "") == url) {
                found = i
                break
            }
        }
        if (found >= 0) {
            bookmarks.remove(found)
        } else {
            bookmarks.put(
                JSONObject()
                    .put("id", nextId(bookmarks))
                    .put("title", webView.title ?: url)
                    .put("url", url)
                    .put("createdAt", System.currentTimeMillis() / 1000)
            )
        }
        saveStore(store)
        updateStar()
    }

    private fun recordHistory(url: String, title: String) {
        if (!url.startsWith("http://") && !url.startsWith("https://")) return
        val store = loadStore() ?: return
        val history = arrayIn(store, "history")
        val lastUrl = if (history.length() > 0) {
            history.optJSONObject(history.length() - 1)?.optString("url")
        } else {
            null
        }
        if (lastUrl != null && storeKey(lastUrl) == storeKey(url)) return
        history.put(
            JSONObject()
                .put("id", nextId(history))
                .put("title", title.ifBlank { url })
                .put("url", storeKey(url))
                .put("visitedAt", System.currentTimeMillis() / 1000)
        )
        saveStore(store)
    }

    private fun showEntriesDialog(title: String, key: String) {
        val store = loadStore()
        val array = store?.let { arrayIn(it, key) } ?: JSONArray()
        if (array.length() == 0) {
            AlertDialog.Builder(this)
                .setTitle(title)
                .setMessage("Nothing here yet.")
                .setPositiveButton("OK", null)
                .show()
            return
        }
        val labels = ArrayList<String>()
        val urls = ArrayList<String>()
        for (i in array.length() - 1 downTo 0) {
            val item = array.optJSONObject(i) ?: continue
            val url = item.optString("url")
            if (url.isBlank()) continue
            labels.add(item.optString("title").ifBlank { url })
            urls.add(url)
        }
        AlertDialog.Builder(this)
            .setTitle(title)
            .setItems(labels.toTypedArray()) { _, which ->
                webView.loadUrl(urls[which])
            }
            .setNegativeButton("Close", null)
            .show()
    }

    private fun refreshSuggestions() {
        if (!::addressField.isInitialized) return
        val merged = linkedSetOf<String>()
        val store = loadStore()
        if (store != null) {
            for (key in listOf("bookmarks", "history")) {
                val array = arrayIn(store, key)
                for (i in array.length() - 1 downTo 0) {
                    val url = array.optJSONObject(i)?.optString("url") ?: continue
                    if (url.startsWith("http")) merged.add(url)
                }
            }
        }
        merged.addAll(popularUrls)
        allSuggestions.clear()
        allSuggestions.addAll(merged.take(80))
        if (::suggestionsAdapter.isInitialized) {
            suggestionsAdapter.clear()
            suggestionsAdapter.addAll(allSuggestions)
            suggestionsAdapter.notifyDataSetChanged()
        }
    }

    private fun loadEntered() {
        val input = addressField.text.toString().trim()
        if (input.isEmpty()) return
        val target = if (input.startsWith("http://") || input.startsWith("https://")) {
            input
        } else {
            "https://$input"
        }
        webView.loadUrl(target)
    }

    override fun onBackPressed() {
        if (::webView.isInitialized && webView.canGoBack()) {
            webView.goBack()
        } else {
            super.onBackPressed()
        }
    }

    override fun onDestroy() {
        if (::webView.isInitialized) {
            webView.destroy()
        }
        super.onDestroy()
    }
}
