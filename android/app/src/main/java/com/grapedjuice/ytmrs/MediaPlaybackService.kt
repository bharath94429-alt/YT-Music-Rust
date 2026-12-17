package com.grapedjuice.ytmrs

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ServiceInfo
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.media.AudioManager
import android.os.Build
import android.os.IBinder
import android.support.v4.media.MediaMetadataCompat
import android.support.v4.media.session.MediaSessionCompat
import android.support.v4.media.session.PlaybackStateCompat
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat
import androidx.media.app.NotificationCompat.MediaStyle
import androidx.media.session.MediaButtonReceiver

/**
 * Foreground Android MediaSession & notification playback service synchronized with Rust `AudioState`.
 */
class MediaPlaybackService : Service() {
    data class Snapshot(
        val title: String = "ytm-rs",
        val artist: String = "",
        val album: String = "",
        val videoId: String = "",
        val durationMs: Long = 0L,
        val positionMs: Long = 0L,
        val playing: Boolean = false,
        val artworkBitmap: Bitmap? = null,
    )

    companion object {
        private const val CHANNEL_ID = "ytm_rs_playback"
        private const val NOTIF_ID = 7401
        private const val ACTION_SYNC = "com.grapedjuice.ytmrs.ACTION_SYNC_MEDIA"

        @Volatile
        private var latestSnapshot = Snapshot()
        @Volatile
        private var lastArtVideoId = ""
        @Volatile
        private var cachedArtBitmap: Bitmap? = null
        @Volatile
        private var isRunning = false
        private val artLock = Any()

        fun updateFromRust(
            context: Context,
            title: String,
            artist: String,
            album: String,
            videoId: String,
            durationMs: Long,
            positionMs: Long,
            playing: Boolean,
            artworkPng: ByteArray?,
        ) {
            val bitmap: Bitmap? = synchronized(artLock) {
                if (artworkPng != null && artworkPng.isNotEmpty()) {
                    cachedArtBitmap = BitmapFactory.decodeByteArray(artworkPng, 0, artworkPng.size)
                    lastArtVideoId = videoId
                } else if (videoId != lastArtVideoId && videoId.isNotEmpty()) {
                    cachedArtBitmap = null
                    lastArtVideoId = videoId
                }
                cachedArtBitmap
            }

            latestSnapshot = Snapshot(
                title = title.ifBlank { "ytm-rs" },
                artist = artist,
                album = album,
                videoId = videoId,
                durationMs = durationMs.coerceAtLeast(0L),
                positionMs = positionMs.coerceAtLeast(0L),
                playing = playing,
                artworkBitmap = bitmap,
            )

            if (!playing && !isRunning) {
                return
            }

            val intent = Intent(context, MediaPlaybackService::class.java).apply {
                action = ACTION_SYNC
            }
            runCatching {
                if (playing && !isRunning) {
                    ContextCompat.startForegroundService(context, intent)
                } else {
                    context.startService(intent)
                }
            }
        }
    }

    private lateinit var mediaSession: MediaSessionCompat
    private lateinit var notificationManager: NotificationManager
    private var noisyReceiverRegistered = false
    private var inForeground = false

    private val noisyReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context?, intent: Intent?) {
            if (intent?.action == AudioManager.ACTION_AUDIO_BECOMING_NOISY) {
                AndroidBridge.nativeOnMediaAction(1, 0L, "")
            }
        }
    }

    override fun onCreate() {
        super.onCreate()
        isRunning = true
        notificationManager = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        ensureChannel()

        mediaSession = MediaSessionCompat(this, "ytm_rs_media_session").apply {
            setCallback(
                object : MediaSessionCompat.Callback() {
                    override fun onPlay() {
                        AndroidBridge.nativeOnMediaAction(0, 0L, "")
                    }

                    override fun onPause() {
                        AndroidBridge.nativeOnMediaAction(1, 0L, "")
                    }

                    override fun onSkipToNext() {
                        AndroidBridge.nativeOnMediaAction(3, 0L, "")
                    }

                    override fun onSkipToPrevious() {
                        AndroidBridge.nativeOnMediaAction(4, 0L, "")
                    }

                    override fun onSeekTo(pos: Long) {
                        AndroidBridge.nativeOnMediaAction(5, pos.coerceAtLeast(0L), "")
                    }

                    override fun onStop() {
                        AndroidBridge.nativeOnMediaAction(6, 0L, "")
                    }
                },
            )
            isActive = true
        }

        runCatching {
            ContextCompat.registerReceiver(
                this,
                noisyReceiver,
                IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY),
                ContextCompat.RECEIVER_NOT_EXPORTED,
            )
            noisyReceiverRegistered = true
        }
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        MediaButtonReceiver.handleIntent(mediaSession, intent)
        val snap = latestSnapshot
        syncMediaSession(snap)
        val notification = buildNotification(snap)

        if (snap.playing) {
            runCatching {
                val fgType = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                    ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK
                } else {
                    0
                }
                ServiceCompat.startForeground(this, NOTIF_ID, notification, fgType)
                inForeground = true
            }
        } else {
            if (!inForeground) {
                // Must call startForeground once if launched via startForegroundService, then detach
                runCatching {
                    val fgType = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                        ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK
                    } else {
                        0
                    }
                    ServiceCompat.startForeground(this, NOTIF_ID, notification, fgType)
                    inForeground = true
                }
            }
            if (inForeground) {
                ServiceCompat.stopForeground(this, ServiceCompat.STOP_FOREGROUND_DETACH)
                inForeground = false
            }
            runCatching {
                notificationManager.notify(NOTIF_ID, notification)
            }
        }
        return START_STICKY
    }

    override fun onDestroy() {
        isRunning = false
        inForeground = false
        if (noisyReceiverRegistered) {
            runCatching { unregisterReceiver(noisyReceiver) }
            noisyReceiverRegistered = false
        }
        mediaSession.isActive = false
        mediaSession.release()
        super.onDestroy()
    }

    override fun onBind(intent: Intent?): IBinder? = null

    private fun ensureChannel() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val channel = NotificationChannel(
                CHANNEL_ID,
                getString(R.string.media_channel_name),
                NotificationManager.IMPORTANCE_LOW,
            ).apply {
                description = getString(R.string.media_channel_desc)
                setShowBadge(false)
            }
            notificationManager.createNotificationChannel(channel)
        }
    }

    private fun syncMediaSession(snap: Snapshot) {
        val meta = MediaMetadataCompat.Builder()
            .putString(MediaMetadataCompat.METADATA_KEY_TITLE, snap.title)
            .putString(MediaMetadataCompat.METADATA_KEY_ARTIST, snap.artist)
            .putString(MediaMetadataCompat.METADATA_KEY_ALBUM, snap.album)
            .putLong(MediaMetadataCompat.METADATA_KEY_DURATION, snap.durationMs)
            .apply {
                if (snap.artworkBitmap != null) {
                    putBitmap(MediaMetadataCompat.METADATA_KEY_ALBUM_ART, snap.artworkBitmap)
                }
            }
            .build()
        mediaSession.setMetadata(meta)

        val stateCode = if (snap.playing) {
            PlaybackStateCompat.STATE_PLAYING
        } else {
            PlaybackStateCompat.STATE_PAUSED
        }
        val state = PlaybackStateCompat.Builder()
            .setActions(
                PlaybackStateCompat.ACTION_PLAY or
                    PlaybackStateCompat.ACTION_PAUSE or
                    PlaybackStateCompat.ACTION_PLAY_PAUSE or
                    PlaybackStateCompat.ACTION_SKIP_TO_NEXT or
                    PlaybackStateCompat.ACTION_SKIP_TO_PREVIOUS or
                    PlaybackStateCompat.ACTION_SEEK_TO or
                    PlaybackStateCompat.ACTION_STOP,
            )
            .setState(stateCode, snap.positionMs, if (snap.playing) 1.0f else 0.0f)
            .build()
        mediaSession.setPlaybackState(state)
    }

    private fun buildNotification(snap: Snapshot): Notification {
        val launchIntent = Intent(this, MainActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
        }
        val contentIntent = PendingIntent.getActivity(
            this,
            0,
            launchIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )

        val prevPending = MediaButtonReceiver.buildMediaButtonPendingIntent(
            this,
            PlaybackStateCompat.ACTION_SKIP_TO_PREVIOUS,
        )
        val playPausePending = MediaButtonReceiver.buildMediaButtonPendingIntent(
            this,
            PlaybackStateCompat.ACTION_PLAY_PAUSE,
        )
        val nextPending = MediaButtonReceiver.buildMediaButtonPendingIntent(
            this,
            PlaybackStateCompat.ACTION_SKIP_TO_NEXT,
        )

        val toggleIcon = if (snap.playing) {
            android.R.drawable.ic_media_pause
        } else {
            android.R.drawable.ic_media_play
        }
        val toggleLabel = if (snap.playing) "Pause" else "Play"

        return NotificationCompat.Builder(this, CHANNEL_ID)
            .setSmallIcon(R.drawable.ic_stat_music)
            .setContentTitle(snap.title)
            .setContentText(snap.artist)
            .setSubText(snap.album.ifBlank { null })
            .setLargeIcon(snap.artworkBitmap)
            .setContentIntent(contentIntent)
            .setVisibility(NotificationCompat.VISIBILITY_PUBLIC)
            .setOnlyAlertOnce(true)
            .setOngoing(snap.playing)
            .addAction(android.R.drawable.ic_media_previous, "Previous", prevPending)
            .addAction(toggleIcon, toggleLabel, playPausePending)
            .addAction(android.R.drawable.ic_media_next, "Next", nextPending)
            .setStyle(
                MediaStyle()
                    .setMediaSession(mediaSession.sessionToken)
                    .setShowActionsInCompactView(0, 1, 2),
            )
            .build()
    }
}
