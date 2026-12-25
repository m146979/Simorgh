package com.madriztra.madifywebview

import android.app.Activity
import android.app.role.RoleManager
import android.content.Intent
import android.os.Build
import android.webkit.WebView
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin

@InvokeArg
class OpenBrowserArgs {
    lateinit var url: String
    var adblockEnabled: Boolean = false
    var desktopEnabled: Boolean = false
    var blockedSuffixes: String? = null
    var popularSites: String? = null
}

@InvokeArg
class DefaultBrowserArgs {
    var checkOnly: Boolean = false
}

@TauriPlugin
class MadifyWebviewPlugin(private val activity: Activity) : Plugin(activity) {

    companion object {
        // Last browser-open arguments, reused for incoming VIEW links.
        private var lastAdblock: Boolean = true
        private var lastDesktop: Boolean = false
        private var lastBlocked: String = ""
        private var lastPopular: String = ""
        private var handledViewUrl: String? = null
    }

    override fun load(webView: WebView) {
        // Cold start via a link (the app was not running).
        handleViewIntent(activity.intent)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        handleViewIntent(intent)
    }

    private fun handleViewIntent(intent: Intent?) {
        if (intent?.action != Intent.ACTION_VIEW) return
        val url = intent.dataString ?: return
        if (url == handledViewUrl) return
        handledViewUrl = url
        val browserIntent = Intent(activity, BrowserActivity::class.java).apply {
            putExtra(BrowserActivity.EXTRA_URL, url)
            putExtra(BrowserActivity.EXTRA_ADBLOCK, lastAdblock)
            putExtra(BrowserActivity.EXTRA_DESKTOP, lastDesktop)
            putExtra(BrowserActivity.EXTRA_BLOCKED, lastBlocked)
            putExtra(BrowserActivity.EXTRA_POPULAR, lastPopular)
        }
        activity.startActivity(browserIntent)
    }

    @Command
    fun openBrowser(invoke: Invoke) {
        try {
            val args = invoke.parseArgs(OpenBrowserArgs::class.java)
            lastAdblock = args.adblockEnabled
            lastDesktop = args.desktopEnabled
            lastBlocked = args.blockedSuffixes ?: ""
            lastPopular = args.popularSites ?: ""
            val intent = Intent(activity, BrowserActivity::class.java)
            intent.putExtra(BrowserActivity.EXTRA_URL, args.url)
            intent.putExtra(BrowserActivity.EXTRA_ADBLOCK, args.adblockEnabled)
            intent.putExtra(BrowserActivity.EXTRA_DESKTOP, args.desktopEnabled)
            intent.putExtra(BrowserActivity.EXTRA_BLOCKED, args.blockedSuffixes ?: "")
            intent.putExtra(BrowserActivity.EXTRA_POPULAR, args.popularSites ?: "")
            activity.startActivity(intent)
            invoke.resolve()
        } catch (ex: Exception) {
            invoke.reject(ex.message ?: "failed to open browser")
        }
    }

    @Command
    fun requestDefaultBrowser(invoke: Invoke) {
        try {
            if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) {
                invoke.reject("RoleManager requires Android 10+")
                return
            }
            val args = invoke.parseArgs(DefaultBrowserArgs::class.java)
            val roleManager = activity.getSystemService(RoleManager::class.java)
            val held = roleManager.isRoleHeld(RoleManager.ROLE_BROWSER)
            val ret = JSObject()
            ret.put("held", held)
            if (!held && !args.checkOnly) {
                val intent = roleManager.createRequestRoleIntent(RoleManager.ROLE_BROWSER)
                activity.startActivityForResult(intent, 0xB10C)
                ret.put("requested", true)
            }
            invoke.resolve(ret)
        } catch (ex: Exception) {
            invoke.reject(ex.message ?: "failed to request default browser role")
        }
    }
}
