package com.madriztra.madifywebview

import android.app.Activity
import android.content.Intent
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.Plugin

@InvokeArg
class OpenBrowserArgs {
    lateinit var url: String
    var adblockEnabled: Boolean = false
    var desktopEnabled: Boolean = false
    var blockedSuffixes: String? = null
}

@TauriPlugin
class MadifyWebviewPlugin(private val activity: Activity) : Plugin(activity) {
    @Command
    fun openBrowser(invoke: Invoke) {
        try {
            val args = invoke.parseArgs(OpenBrowserArgs::class.java)
            val intent = Intent(activity, BrowserActivity::class.java)
            intent.putExtra(BrowserActivity.EXTRA_URL, args.url)
            intent.putExtra(BrowserActivity.EXTRA_ADBLOCK, args.adblockEnabled)
            intent.putExtra(BrowserActivity.EXTRA_DESKTOP, args.desktopEnabled)
            intent.putExtra(BrowserActivity.EXTRA_BLOCKED, args.blockedSuffixes ?: "")
            activity.startActivity(intent)
            invoke.resolve()
        } catch (ex: Exception) {
            invoke.reject(ex.message ?: "failed to open browser")
        }
    }
}
