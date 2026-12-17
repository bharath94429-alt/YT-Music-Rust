package com.grapedjuice.ytmrs

import android.app.Activity
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Environment
import android.os.Handler
import android.os.Looper
import android.view.HapticFeedbackConstants
import android.view.WindowManager
import java.io.File
import java.lang.ref.WeakReference

/**
 * Static JNI bridge between `crates/ytm-android` and Android platform services.
 * All native symbols and Kotlin static signatures are matched 1:1 with `crates/ytm-android/src/lib.rs`.
 */
object AndroidBridge {
    private val mainHandler = Handler(Looper.getMainLooper())
    @Volatile
    private var hostActivityRef: WeakReference<Activity>? = null
    @Volatile
    private var appContext: Context? = null

    private val launcherAliases = mapOf(
        "classic" to ".LauncherClassic",
        "official" to ".LauncherOfficial",
        "smilering" to ".LauncherSmilering",
        "gear" to ".LauncherGear",
        "wave" to ".LauncherWave",
        "vinyl" to ".LauncherVinyl",
        "lyrics" to ".LauncherLyrics",
        "duet" to ".LauncherDuet",
        "kawarp" to ".LauncherKawarp",
        "fluent" to ".LauncherFluent",
    )

    // Java -> Rust JNI callbacks (implemented in libytm_android.so)
    @JvmStatic
    external fun nativeOnLoginCookie(kind: Int, cookie: String)

    @JvmStatic
    external fun nativeOnMediaAction(actionKind: Int, argLong: Long, argStr: String)

    @JvmStatic
    external fun nativeOnInsetsChanged(
        top: Float,
        bottom: Float,
        left: Float,
        right: Float,
        imeBottom: Float,
    )

    @JvmStatic
    external fun nativeOnBackPressed()

    @JvmStatic
    external fun nativeOnRecognitionPcm(samples: FloatArray)

    @JvmStatic
    external fun nativeOnSoftInputChanged(
        text: String,
        selStart: Int,
        selEnd: Int,
        dismissed: Boolean,
    )

    @JvmStatic
    external fun nativeOnEditorAction(action: Int)

    // Rust -> Kotlin JNI calls
    @JvmStatic
    fun setHostActivity(activity: Activity) {
        hostActivityRef = WeakReference(activity)
        appContext = activity.applicationContext
    }

    internal fun currentActivity(): Activity? = hostActivityRef?.get()

    internal fun requireContext(): Context? = appContext ?: hostActivityRef?.get()?.applicationContext

    @JvmStatic
    fun getDataDirPath(): String {
        val ctx = requireContext() ?: return "/data/data/com.grapedjuice.ytmrs/files"
        return ctx.filesDir.absolutePath
    }

    @JvmStatic
    fun getCacheDirPath(): String {
        val ctx = requireContext() ?: return "/data/data/com.grapedjuice.ytmrs/cache"
        return ctx.cacheDir.absolutePath
    }

    @JvmStatic
    fun getDownloadDirPath(): String {
        val ctx = requireContext() ?: return "/data/data/com.grapedjuice.ytmrs/files/downloads"
        val dir = ctx.getExternalFilesDir(Environment.DIRECTORY_MUSIC)
            ?: File(ctx.filesDir, "downloads")
        if (!dir.exists()) {
            dir.mkdirs()
        }
        return dir.absolutePath
    }

    @JvmStatic
    fun getSecret(key: String): String? {
        val ctx = requireContext() ?: return null
        return KeystoreVault.getSecret(ctx, key)
    }

    @JvmStatic
    fun setSecret(key: String, value: String) {
        val ctx = requireContext() ?: return
        KeystoreVault.setSecret(ctx, key, value)
    }

    @JvmStatic
    fun deleteSecret(key: String) {
        val ctx = requireContext() ?: return
        KeystoreVault.deleteSecret(ctx, key)
    }

    @JvmStatic
    fun openLoginWebView(kind: Int, authUrl: String) {
        val act = currentActivity()
        val ctx = act ?: requireContext() ?: return
        mainHandler.post {
            val intent = Intent(ctx, LoginWebViewActivity::class.java).apply {
                putExtra(LoginWebViewActivity.EXTRA_KIND, kind)
                putExtra(LoginWebViewActivity.EXTRA_URL, authUrl)
                if (act == null) {
                    addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                }
            }
            (act ?: ctx).startActivity(intent)
        }
    }

    @JvmStatic
    fun updateMediaSession(
        title: String,
        artist: String,
        album: String,
        videoId: String,
        durationMs: Long,
        positionMs: Long,
        playing: Boolean,
        artworkPng: ByteArray?,
    ) {
        val ctx = requireContext() ?: return
        MediaPlaybackService.updateFromRust(
            context = ctx,
            title = title,
            artist = artist,
            album = album,
            videoId = videoId,
            durationMs = durationMs,
            positionMs = positionMs,
            playing = playing,
            artworkPng = artworkPng,
        )
    }

    @JvmStatic
    fun setKeepScreenOn(keepOn: Boolean) {
        val act = currentActivity() ?: return
        mainHandler.post {
            if (keepOn) {
                act.window?.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
            } else {
                act.window?.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
            }
        }
    }

    @JvmStatic
    fun setAppIconStyle(styleId: String) {
        val ctx = requireContext() ?: return
        val normalized = if (launcherAliases.containsKey(styleId)) styleId else "classic"
        val pm = ctx.packageManager
        val pkg = ctx.packageName
        for ((key, aliasSuffix) in launcherAliases) {
            val state = if (key == normalized) {
                PackageManager.COMPONENT_ENABLED_STATE_ENABLED
            } else {
                PackageManager.COMPONENT_ENABLED_STATE_DISABLED
            }
            runCatching {
                pm.setComponentEnabledSetting(
                    ComponentName(pkg, pkg + aliasSuffix),
                    state,
                    PackageManager.DONT_KILL_APP,
                )
            }
        }
    }

    @JvmStatic
    fun syncSoftInputText(text: String, imeSearch: Boolean) {
        val act = currentActivity() as? MainActivity ?: return
        mainHandler.post {
            runCatching {
                act.syncTextFromRust(text, imeSearch)
            }
        }
    }

    @JvmStatic
    fun hapticFeedback() {
        val act = currentActivity() ?: return
        mainHandler.post {
            act.window?.decorView?.performHapticFeedback(
                HapticFeedbackConstants.KEYBOARD_TAP,
                HapticFeedbackConstants.FLAG_IGNORE_VIEW_SETTING,
            )
        }
    }

    @JvmStatic
    fun startRecognitionCapture(): Boolean {
        val act = currentActivity() ?: return false
        return PlaybackCaptureHelper.start(act)
    }

    @JvmStatic
    fun stopRecognitionCapture() {
        PlaybackCaptureHelper.stop()
    }

    @JvmStatic
    fun shareUrl(title: String, url: String) {
        val act = currentActivity()
        val ctx = act ?: requireContext() ?: return
        mainHandler.post {
            val send = Intent(Intent.ACTION_SEND).apply {
                type = "text/plain"
                putExtra(Intent.EXTRA_SUBJECT, title)
                putExtra(Intent.EXTRA_TEXT, url)
            }
            val chooser = Intent.createChooser(send, title).apply {
                if (act == null) {
                    addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                }
            }
            (act ?: ctx).startActivity(chooser)
        }
    }
}
