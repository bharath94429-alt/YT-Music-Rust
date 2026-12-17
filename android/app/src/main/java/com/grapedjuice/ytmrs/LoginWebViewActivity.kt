package com.grapedjuice.ytmrs

import android.annotation.SuppressLint
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.view.Menu
import android.view.MenuItem
import android.webkit.CookieManager
import android.webkit.WebChromeClient
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.Toast
import androidx.appcompat.app.AppCompatActivity

/**
 * In-app WebView login activity capturing authenticated session cookies / OAuth completion
 * for YouTube Music (`SAPISID`), Spotify (`sp_dc`), and Last.fm.
 */
class LoginWebViewActivity : AppCompatActivity() {
    companion object {
        const val EXTRA_KIND = "login_kind"
        const val EXTRA_URL = "login_url"
        private const val MENU_DONE = 1
    }

    private lateinit var webView: WebView
    private var kind: Int = 0
    private var captured = false
    private val pollHandler = Handler(Looper.getMainLooper())
    private val pollRunnable = object : Runnable {
        override fun run() {
            if (!captured && !isFinishing) {
                inspectCookies(manualCheck = false)
                pollHandler.postDelayed(this, 1200L)
            }
        }
    }

    @SuppressLint("SetJavaScriptEnabled")
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        kind = intent.getIntExtra(EXTRA_KIND, 0)
        val initialUrl = intent.getStringExtra(EXTRA_URL)?.takeIf { it.isNotBlank() }
            ?: defaultUrlForKind(kind)

        supportActionBar?.apply {
            setDisplayHomeAsUpEnabled(true)
            title = when (kind) {
                1 -> "Sign in to Spotify"
                2 -> "Authorize Last.fm"
                else -> "Sign in to YouTube Music"
            }
        }

        webView = WebView(this).apply {
            settings.javaScriptEnabled = true
            settings.domStorageEnabled = true
            // Remove WebView marker token for standard Google/Spotify web compatibility
            val defaultUa = settings.userAgentString
            if (defaultUa.contains("; wv")) {
                settings.userAgentString = defaultUa.replace("; wv", "")
            }
        }
        setContentView(webView)

        val cm = CookieManager.getInstance()
        cm.setAcceptCookie(true)
        cm.setAcceptThirdPartyCookies(webView, true)

        webView.webChromeClient = WebChromeClient()
        webView.webViewClient = object : WebViewClient() {
            override fun onPageFinished(view: WebView?, url: String?) {
                super.onPageFinished(view, url)
                inspectCookies(manualCheck = false, loadedUrl = url)
            }
        }

        webView.loadUrl(initialUrl)
        pollHandler.postDelayed(pollRunnable, 1500L)
    }

    override fun onCreateOptionsMenu(menu: Menu): Boolean {
        menu.add(0, MENU_DONE, 0, "Done")
            .setShowAsAction(MenuItem.SHOW_AS_ACTION_ALWAYS)
        return true
    }

    override fun onOptionsItemSelected(item: MenuItem): Boolean {
        return when (item.itemId) {
            android.R.id.home -> {
                finish()
                true
            }
            MENU_DONE -> {
                if (kind == 2) {
                    captured = true
                    AndroidBridge.nativeOnLoginCookie(2, "ok")
                    finish()
                } else {
                    inspectCookies(manualCheck = true)
                }
                true
            }
            else -> super.onOptionsItemSelected(item)
        }
    }

    override fun onDestroy() {
        pollHandler.removeCallbacks(pollRunnable)
        webView.destroy()
        super.onDestroy()
    }

    private fun defaultUrlForKind(kind: Int): String = when (kind) {
        1 -> "https://accounts.spotify.com/en/login?continue=https%3A%2F%2Fopen.spotify.com%2F"
        2 -> "https://www.last.fm/api/auth/"
        else -> "https://accounts.google.com/ServiceLogin?service=youtube&continue=https%3A%2F%2Fmusic.youtube.com%2F"
    }

    private fun inspectCookies(manualCheck: Boolean, loadedUrl: String? = null) {
        if (captured) return
        val cm = CookieManager.getInstance()
        when (kind) {
            0 -> {
                val ytmCookie = cm.getCookie("https://music.youtube.com").orEmpty()
                if (ytmCookie.contains("SAPISID=") || ytmCookie.contains("__Secure-3PAPISID=")) {
                    captured = true
                    cm.flush()
                    AndroidBridge.nativeOnLoginCookie(0, ytmCookie)
                    Toast.makeText(this, "Signed in to YouTube Music", Toast.LENGTH_SHORT).show()
                    finish()
                } else if (manualCheck) {
                    Toast.makeText(this, "Please complete Google sign-in first", Toast.LENGTH_SHORT).show()
                }
            }
            1 -> {
                val cookie = cm.getCookie("https://open.spotify.com").orEmpty()
                val spDc = extractCookiePair(cookie, "sp_dc")
                if (!spDc.isNullOrBlank()) {
                    captured = true
                    cm.flush()
                    AndroidBridge.nativeOnLoginCookie(1, spDc)
                    Toast.makeText(this, "Signed in to Spotify", Toast.LENGTH_SHORT).show()
                    finish()
                } else if (manualCheck) {
                    Toast.makeText(this, "Please finish signing in to Spotify", Toast.LENGTH_SHORT).show()
                }
            }
            2 -> {
                val u = loadedUrl.orEmpty()
                if (u.contains("/api/auth") && (u.contains("grant") || u.contains("authorized"))) {
                    captured = true
                    AndroidBridge.nativeOnLoginCookie(2, "ok")
                    Toast.makeText(this, "Last.fm authorization received", Toast.LENGTH_SHORT).show()
                    finish()
                }
            }
        }
    }

    private fun extractCookiePair(cookieHeader: String, name: String): String? {
        for (part in cookieHeader.split(";")) {
            val trimmed = part.trim()
            if (trimmed.startsWith("$name=")) {
                return trimmed.substringAfter("$name=").trim().takeIf { it.isNotEmpty() }
            }
        }
        return null
    }
}
