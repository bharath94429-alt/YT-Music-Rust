package com.grapedjuice.ytmrs

import android.Manifest
import android.annotation.SuppressLint
import android.app.Activity
import android.content.pm.PackageManager
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.MediaRecorder
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat
import java.util.concurrent.atomic.AtomicBoolean

/**
 * 16 kHz mono AudioRecord helper streaming PCM float chunks to Rust's Shazam/song recognizer.
 */
object PlaybackCaptureHelper {
    private const val SAMPLE_RATE = 16000
    private const val REQ_RECORD_AUDIO = 1002
    private val running = AtomicBoolean(false)
    private var workerThread: Thread? = null
    @Volatile
    private var activeRecord: AudioRecord? = null

    @SuppressLint("MissingPermission")
    @Synchronized
    fun start(activity: Activity): Boolean {
        if (running.get()) return true

        val hasPerm = ContextCompat.checkSelfPermission(
            activity,
            Manifest.permission.RECORD_AUDIO,
        ) == PackageManager.PERMISSION_GRANTED
        if (!hasPerm) {
            activity.runOnUiThread {
                ActivityCompat.requestPermissions(
                    activity,
                    arrayOf(Manifest.permission.RECORD_AUDIO),
                    REQ_RECORD_AUDIO,
                )
            }
            return false
        }

        val minBuf = AudioRecord.getMinBufferSize(
            SAMPLE_RATE,
            AudioFormat.CHANNEL_IN_MONO,
            AudioFormat.ENCODING_PCM_16BIT,
        )
        if (minBuf <= 0) return false

        val rec = runCatching {
            AudioRecord(
                MediaRecorder.AudioSource.MIC,
                SAMPLE_RATE,
                AudioFormat.CHANNEL_IN_MONO,
                AudioFormat.ENCODING_PCM_16BIT,
                (minBuf * 2).coerceAtLeast(8192),
            )
        }.getOrNull() ?: return false

        if (rec.state != AudioRecord.STATE_INITIALIZED) {
            rec.release()
            return false
        }

        activeRecord = rec
        running.set(true)
        rec.startRecording()

        workerThread = Thread(
            {
                val shortBuf = ShortArray(2048)
                try {
                    while (running.get()) {
                        val read = rec.read(shortBuf, 0, shortBuf.size)
                        if (read > 0) {
                            val floats = FloatArray(read)
                            for (i in 0 until read) {
                                floats[i] = shortBuf[i] / 32768f
                            }
                            AndroidBridge.nativeOnRecognitionPcm(floats)
                        } else if (read < 0) {
                            break
                        }
                    }
                } finally {
                    runCatching { rec.stop() }
                    runCatching { rec.release() }
                    if (activeRecord === rec) {
                        activeRecord = null
                    }
                    running.set(false)
                }
            },
            "ytm-rs-rec-pcm",
        ).apply {
            isDaemon = true
            start()
        }
        return true
    }

    @Synchronized
    fun stop() {
        running.set(false)
        runCatching { activeRecord?.stop() }
        workerThread?.interrupt()
        workerThread = null
    }
}
