package io.github.slatkin.mbv

import android.app.ForegroundServiceStartNotAllowedException
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.Service
import android.content.Intent
import android.content.pm.ServiceInfo
import android.media.session.MediaSession
import android.media.session.PlaybackState
import android.os.Binder
import android.os.Build
import android.os.IBinder
import android.os.SystemClock
import android.util.Log
import android.view.Surface
import dev.jdtech.mpv.MPVLib
import java.io.File
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors
import kotlin.math.abs

/**
 * The `mediaPlayback` foreground service that owns the single in-process
 * `libmpv` instance and the `mbvd` daemon (design D3, D5).
 *
 * `onCreate` exports the device CA bundle, then initializes `MPVLib` with the
 * spike-proven options and an IPC socket `mbvd` connects to. `onStartCommand`
 * promotes the service to foreground and starts the daemon over
 * [MbvBridge.startDaemon] on a worker thread. A bound Activity attaches and
 * detaches its video `Surface` through [LocalBinder]; with the surface gone,
 * `vid=no` keeps audio advancing. Media keys go to the Player owner, never to
 * `libmpv` directly.
 */
class MpvService : Service() {
    private var mpv: MPVLib? = null
    private var mediaSession: MediaSession? = null
    private var ctrlClient: CtrlClient? = null
    private var caBundlePath: String? = null
    private val daemonExecutor: ExecutorService = Executors.newSingleThreadExecutor()

    private var paused: Boolean = true
    private var timePos: Double = 0.0
    private var duration: Double = 0.0
    private var publishedPos: Double = 0.0
    private var publishedAtMs: Long = 0L
    private val mpvSocket: File by lazy { File(filesDir, MPV_SOCKET_NAME) }

    private val mpvObserver = object : MPVLib.EventObserver {
        override fun eventProperty(property: String, value: Boolean) {
            when (property) {
                "pause" -> {
                    paused = value
                    publishPlaybackState()
                }
                "idle-active" -> if (value) {
                    paused = true
                    timePos = 0.0
                    duration = 0.0
                    publishPlaybackState()
                    publishMetadata(null)
                }
            }
        }

        override fun eventProperty(property: String, value: Double) {
            when (property) {
                "time-pos" -> {
                    timePos = value
                    // MediaSession extrapolates the position itself, so
                    // publish only when it has drifted from that.
                    if (abs(value - extrapolatedPos()) > POSITION_DRIFT_SECS) {
                        publishPlaybackState()
                    }
                }
                "duration" -> {
                    duration = value
                    publishPlaybackState()
                }
            }
        }

        override fun eventProperty(property: String, value: String) {
            if (property == "media-title") publishMetadata(value)
        }
    }

    /** The binder a bound Activity receives to attach and detach its surface. */
    inner class LocalBinder : Binder() {
        fun attachSurface(surface: Surface) = this@MpvService.attachSurface(surface)
        fun detachSurface() = this@MpvService.detachSurface()
    }

    override fun onCreate() {
        super.onCreate()
        caBundlePath = CaBundleExporter.export(this)
        createMpv()
        // The client retries until the daemon's socket is up.
        ctrlClient = CtrlClient(CtrlClient.socketFileFor(filesDir), appVersion()).also { it.start() }
        createMediaSession()
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        try {
            startAsForeground()
        } catch (error: ForegroundServiceStartNotAllowedException) {
            Log.w(TAG, "foreground start refused", error)
            return START_NOT_STICKY
        } catch (error: SecurityException) {
            Log.w(TAG, "foreground start refused", error)
            return START_NOT_STICKY
        }
        startDaemon()
        return START_STICKY
    }

    override fun onBind(intent: Intent?): IBinder = LocalBinder()

    override fun onDestroy() {
        daemonExecutor.execute {
            val status = MbvBridge.stopDaemon()
            Log.i(TAG, "daemon stopped: $status")
        }
        daemonExecutor.shutdown()
        ctrlClient?.close()
        ctrlClient = null
        mediaSession?.release()
        mediaSession = null
        mpv?.destroy()
        mpv = null
        super.onDestroy()
    }

    /**
     * Attaches the Activity's surface and re-enables video output; audio keeps
     * advancing after [detachSurface] and re-attaching resumes video without
     * touching the playback position.
     */
    fun attachSurface(surface: Surface) {
        mpv?.attachSurface(surface)
        mpv?.setPropertyString("vid", "auto")
    }

    /** Drops the surface and disables video output, keeping audio playback. */
    fun detachSurface() {
        mpv?.detachSurface()
        mpv?.setPropertyString("vid", "no")
    }

    private fun createMpv() {
        val created = MPVLib.create(applicationContext)
        if (created == null) {
            Log.e(TAG, "MPVLib.create returned null; playback is unavailable")
            return
        }
        val mpv = created
        mpv.setOptionString("input-ipc-server", mpvSocket.absolutePath)
        caBundlePath?.let { mpv.setOptionString("tls-ca-file", it) }
        mpv.setOptionString("idle", "yes")
        mpv.setOptionString("vo", "gpu")
        mpv.setOptionString("gpu-context", "android")
        mpv.setOptionString("hwdec", "mediacodec")
        mpv.setOptionString("ao", "audiotrack")
        mpv.init()
        for ((property, format) in OBSERVED_PROPERTIES) {
            mpv.observeProperty(property, format)
        }
        mpv.addObserver(mpvObserver)
        this.mpv = mpv
    }

    private fun createMediaSession() {
        val session = MediaSession(this, SESSION_TAG)
        session.setCallback(object : MediaSession.Callback() {
            override fun onPlay() = sendIntent(PlaybackAction.SetPaused(false))
            override fun onPause() = sendIntent(PlaybackAction.SetPaused(true))
            override fun onStop() = sendIntent(PlaybackAction.Stop)
            override fun onSkipToNext() = sendIntent(PlaybackAction.Next)
            override fun onSkipToPrevious() = sendIntent(PlaybackAction.Previous)
            override fun onSeekTo(pos: Long) {
                ctrlClient?.sendAsync(SeekAbsoluteCmd(pos / 1000.0))
            }
        })
        session.isActive = true
        mediaSession = session
        publishPlaybackState()
    }

    /** Media keys go to the Player owner, which holds playback authority. */
    private fun sendIntent(action: PlaybackAction) {
        ctrlClient?.sendIntent(action)
    }

    private fun startDaemon() {
        daemonExecutor.execute {
            val configDir = File(filesDir, CONFIG_DIR_NAME).apply { mkdirs() }
            val stateDir = File(filesDir, STATE_DIR_NAME).apply { mkdirs() }
            val runtimeDir = File(filesDir, CtrlClient.RUN_DIR).apply { mkdirs() }
            val status = MbvBridge.startDaemon(
                configDir.absolutePath,
                stateDir.absolutePath,
                cacheDir.absolutePath,
                runtimeDir.absolutePath,
                mpvSocket.absolutePath,
                caBundlePath ?: "",
            )
            Log.i(TAG, "daemon status: $status")
        }
    }

    private fun startAsForeground() {
        val notification = buildNotification()
        if (Build.VERSION.SDK_INT >= 29) {
            startForeground(
                NOTIFICATION_ID,
                notification,
                ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK,
            )
        } else {
            startForeground(NOTIFICATION_ID, notification)
        }
    }

    private fun buildNotification(): Notification {
        val manager = getSystemService(NotificationManager::class.java)
        if (manager.getNotificationChannel(CHANNEL_ID) == null) {
            manager.createNotificationChannel(
                NotificationChannel(CHANNEL_ID, "Playback", NotificationManager.IMPORTANCE_LOW),
            )
        }
        return Notification.Builder(this, CHANNEL_ID)
            .setSmallIcon(android.R.drawable.ic_media_play)
            .setContentTitle("mbvd")
            .setOngoing(true)
            .build()
    }

    private fun extrapolatedPos(): Double {
        if (paused) return publishedPos
        return publishedPos + (SystemClock.elapsedRealtime() - publishedAtMs) / 1000.0
    }

    private fun publishPlaybackState() {
        publishedPos = timePos
        publishedAtMs = SystemClock.elapsedRealtime()
        val state =
            if (paused) PlaybackState.STATE_PAUSED else PlaybackState.STATE_PLAYING
        val actions = PlaybackState.ACTION_PLAY or
            PlaybackState.ACTION_PAUSE or
            PlaybackState.ACTION_PLAY_PAUSE or
            PlaybackState.ACTION_STOP or
            PlaybackState.ACTION_SKIP_TO_NEXT or
            PlaybackState.ACTION_SKIP_TO_PREVIOUS or
            PlaybackState.ACTION_SEEK_TO
        val playbackState = PlaybackState.Builder()
            .setState(state, (timePos * 1000).toLong(), if (paused) 0f else 1f)
            .setActions(actions)
            .build()
        mediaSession?.setPlaybackState(playbackState)
    }

    private fun publishMetadata(title: String?) {
        val builder = android.media.MediaMetadata.Builder()
        if (title != null) builder.putString(android.media.MediaMetadata.METADATA_KEY_TITLE, title)
        if (duration > 0.0) {
            builder.putLong(
                android.media.MediaMetadata.METADATA_KEY_DURATION,
                (duration * 1000).toLong(),
            )
        }
        mediaSession?.setMetadata(builder.build())
    }

    companion object {
        private const val TAG = "mbv"
        private const val CHANNEL_ID = "playback"
        private const val SESSION_TAG = "mbv"
        private const val NOTIFICATION_ID = 1
        private const val POSITION_DRIFT_SECS = 1.0
        private const val MPV_SOCKET_NAME = "mpv.sock"
        private const val CONFIG_DIR_NAME = "config"
        private const val STATE_DIR_NAME = "state"

        /** The playback state `MediaSession` mirrors, as mpv properties. */
        val OBSERVED_PROPERTIES = mapOf(
            "pause" to MPVLib.MpvFormat.MPV_FORMAT_FLAG,
            "idle-active" to MPVLib.MpvFormat.MPV_FORMAT_FLAG,
            "time-pos" to MPVLib.MpvFormat.MPV_FORMAT_DOUBLE,
            "duration" to MPVLib.MpvFormat.MPV_FORMAT_DOUBLE,
            "media-title" to MPVLib.MpvFormat.MPV_FORMAT_STRING,
        )
    }
}
