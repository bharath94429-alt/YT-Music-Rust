package com.grapedjuice.ytmrs

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Color
import android.os.Build
import android.os.Bundle
import android.text.InputType
import android.view.WindowManager
import android.view.inputmethod.EditorInfo
import androidx.activity.OnBackPressedCallback
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat
import androidx.core.graphics.Insets
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import com.google.androidgamesdk.GameActivity
import com.google.androidgamesdk.gametextinput.State

class MainActivity : GameActivity() {
    companion object {
        private const val REQ_NOTIFICATIONS = 1001

        init {
            System.loadLibrary("c++_shared")
            System.loadLibrary("ytm_android")
        }
    }

    @Volatile
    internal var lastSyncedFromRust: String = ""

    override fun stateChanged(newState: State?, dismissed: Boolean) {
        super.stateChanged(newState, dismissed)
        val txt = newState?.text ?: ""
        val selStart = newState?.selectionStart ?: txt.length
        val selEnd = newState?.selectionEnd ?: txt.length
        if (txt == lastSyncedFromRust && !dismissed) {
            return
        }
        lastSyncedFromRust = txt
        AndroidBridge.nativeOnSoftInputChanged(txt, selStart, selEnd, dismissed)
    }

    override fun onEditorAction(action: Int) {
        super.onEditorAction(action)
        AndroidBridge.nativeOnEditorAction(action)
    }

    override fun onImeInsetsChanged(insets: Insets) {
        super.onImeInsetsChanged(insets)
        val density = resources.displayMetrics.density.coerceAtLeast(1f)
        val rootInsets = ViewCompat.getRootWindowInsets(window.decorView) ?: return
        val sysBars = rootInsets.getInsets(
            WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout(),
        )
        AndroidBridge.nativeOnInsetsChanged(
            top = (sysBars.top / density).coerceAtLeast(0f),
            bottom = (sysBars.bottom / density).coerceAtLeast(0f),
            left = (sysBars.left / density).coerceAtLeast(0f),
            right = (sysBars.right / density).coerceAtLeast(0f),
            imeBottom = (insets.bottom / density).coerceAtLeast(0f),
        )
    }

    fun syncTextFromRust(text: String, imeSearch: Boolean) {
        lastSyncedFromRust = text
        val imeAction = if (imeSearch) {
            EditorInfo.IME_ACTION_SEARCH
        } else {
            EditorInfo.IME_ACTION_DONE
        }
        setImeEditorInfoFields(
            InputType.TYPE_CLASS_TEXT,
            imeAction,
            EditorInfo.TYPE_TEXT_FLAG_AUTO_CORRECT,
        )
        setTextInputState(State(text, text.length, text.length, -1, -1))
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        AndroidBridge.setHostActivity(this)

        // Edge-to-edge transparent system bars + cutout extension
        WindowCompat.setDecorFitsSystemWindows(window, false)
        @Suppress("DEPRECATION")
        window.statusBarColor = Color.TRANSPARENT
        @Suppress("DEPRECATION")
        window.navigationBarColor = Color.TRANSPARENT
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            window.attributes = window.attributes.apply {
                layoutInDisplayCutoutMode =
                    WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES
            }
        }

        super.onCreate(savedInstanceState)

        val controller = WindowInsetsControllerCompat(window, window.decorView)
        controller.isAppearanceLightStatusBars = false
        controller.isAppearanceLightNavigationBars = false

        setupInsetsListener()
        setupBackNavigation()
        requestNotificationPermissionIfNeeded()
        dispatchDeepLinkIntent(intent)
    }

    override fun onResume() {
        super.onResume()
        AndroidBridge.setHostActivity(this)
        ViewCompat.requestApplyInsets(window.decorView)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        dispatchDeepLinkIntent(intent)
    }

    private fun setupInsetsListener() {
        val density = resources.displayMetrics.density.coerceAtLeast(1f)
        ViewCompat.setOnApplyWindowInsetsListener(window.decorView) { view, windowInsets ->
            val sysBars = windowInsets.getInsets(
                WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout(),
            )
            val ime = windowInsets.getInsets(WindowInsetsCompat.Type.ime())
            AndroidBridge.nativeOnInsetsChanged(
                top = (sysBars.top / density).coerceAtLeast(0f),
                bottom = (sysBars.bottom / density).coerceAtLeast(0f),
                left = (sysBars.left / density).coerceAtLeast(0f),
                right = (sysBars.right / density).coerceAtLeast(0f),
                imeBottom = (ime.bottom / density).coerceAtLeast(0f),
            )
            ViewCompat.onApplyWindowInsets(view, windowInsets)
        }
        ViewCompat.requestApplyInsets(window.decorView)
    }

    private fun setupBackNavigation() {
        onBackPressedDispatcher.addCallback(
            this,
            object : OnBackPressedCallback(true) {
                override fun handleOnBackPressed() {
                    AndroidBridge.nativeOnBackPressed()
                }
            },
        )
    }

    private fun requestNotificationPermissionIfNeeded() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            val granted = ContextCompat.checkSelfPermission(
                this,
                Manifest.permission.POST_NOTIFICATIONS,
            ) == PackageManager.PERMISSION_GRANTED
            if (!granted) {
                ActivityCompat.requestPermissions(
                    this,
                    arrayOf(Manifest.permission.POST_NOTIFICATIONS),
                    REQ_NOTIFICATIONS,
                )
            }
        }
    }

    private fun dispatchDeepLinkIntent(intent: Intent?) {
        val url = intent?.dataString?.takeIf { it.isNotBlank() } ?: return
        AndroidBridge.nativeOnMediaAction(8, 0L, url)
    }
}
