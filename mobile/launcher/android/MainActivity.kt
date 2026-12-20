package dev.dioxus.main

import android.view.KeyEvent
import android.webkit.JavascriptInterface
import android.webkit.WebView

typealias BuildConfig = com.OpenBill.app.BuildConfig

class MainActivity : WryActivity() {
    override val handleBackNavigation: Boolean = false

    private var web: WebView? = null

    override fun onWebViewCreate(webView: WebView) {
        web = webView
        webView.addJavascriptInterface(Bridge(), "OpenBillAndroid")
    }

    override fun onKeyDown(keyCode: Int, event: KeyEvent?): Boolean {
        val view = web
        if (keyCode == KeyEvent.KEYCODE_BACK && view != null) {
            view.evaluateJavascript(
                "window.__obBack ? window.__obBack() : OpenBillAndroid.exit()",
                null
            )
            return true
        }
        return super.onKeyDown(keyCode, event)
    }

    inner class Bridge {
        @JavascriptInterface
        fun exit() {
            runOnUiThread { finish() }
        }
    }
}
