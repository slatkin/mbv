package io.github.slatkin.mbv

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
import android.hardware.display.DisplayManager
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.media.MediaMetadata
import android.media.session.MediaSession
import android.media.session.PlaybackState
import android.os.Binder
import android.os.Build
import android.os.IBinder
import android.os.SystemClock
import android.util.Log
import android.view.Display
import android.view.Surface
import dev.jdtech.mpv.MPVLib
import java.io.File
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors
import java.util.concurrent.RejectedExecutionException
import kotlin.math.abs

/**
 * The `mediaPlayback` foreground service that owns the single in-process
 * `libmpv` instance, the `mbvd` daemon, and the `snapclient` child process
 * (design D1, D3, D5).
 *
 * `onCreate` starts the worker that exports the device CA bundle and subtitle
 * fontconfig config, then initializes `MPVLib` with Android TV playback
 * defaults (`vo=gpu`, `hwdec=mediacodec-copy`, `ao=audiotrack,opensles`) and
 * an IPC socket `mbvd` connects to, off the main
 * thread so foreground-service startup is not delayed. `onStartCommand`
 * promotes the service to foreground and starts the daemon over
 * [MbvBridge.startDaemon] on the same worker. The first `onStartCommand` also
 * creates the [SnapclientRunner], which runs `libsnapclient.so` from the native
 * library directory, and `onDestroy` stops that runner with the service. A
 * bound Activity attaches,
 * resizes, and detaches its video `Surface` through [LocalBinder]; with the
 * surface gone, `vo=null` and `vid=no` keep audio advancing cleanly. Media
 * keys, audio-focus loss, and becoming-noisy events route through the Player
 * owner, never mutating `libmpv` playback state directly.
 */
class MpvService : Service() {
    @Volatile
    private var mpv: MPVLib? = null
    @Volatile
    private var mediaSession: MediaSession? = null
    private var ctrlClient: CtrlClient? = null
    private var caBundlePath: String? = null
    private var snapclientRunner: SnapclientRunner? = null
    @Volatile private var attachedSurface: Surface? = null
    private val daemonExecutor: ExecutorService = Executors.newSingleThreadExecutor()
    private val audioFocusLock = Any()

    private val audioManager: AudioManager by lazy { getSystemService(AudioManager::class.java) }
    private val audioAttributes: AudioAttributes by lazy {
        AudioAttributes.Builder()
            .setUsage(AudioAttributes.USAGE_MEDIA)
            .setContentType(AudioAttributes.CONTENT_TYPE_MOVIE)
            .build()
    }
    private val audioFocusListener = AudioManager.OnAudioFocusChangeListener { change ->
        val action: PlaybackAction? = synchronized(audioFocusLock) {
            when (change) {
                AudioManager.AUDIOFOCUS_GAIN -> {
                    hasAudioFocus = true
                    setDucked(false)
                    if (resumeOnFocusGain) {
                        resumeOnFocusGain = false
                        PlaybackAction.SetPaused(false)
                    } else {
                        null
                    }
                }
                AudioManager.AUDIOFOCUS_LOSS -> {
                    hasAudioFocus = false
                    resumeOnFocusGain = false
                    setDucked(false)
                    if (!paused && !idleActive) PlaybackAction.SetPaused(true) else null
                }
                AudioManager.AUDIOFOCUS_LOSS_TRANSIENT -> {
                    hasAudioFocus = false
                    if (!paused && !idleActive) {
                        resumeOnFocusGain = true
                        PlaybackAction.SetPaused(true)
                    } else {
                        null
                    }
                }
                AudioManager.AUDIOFOCUS_LOSS_TRANSIENT_CAN_DUCK -> {
                    // Duck via `volume-gain` rather than `volume` so `mbvd`'s
                    // authoritative volume level stays untouched.
                    setDucked(true)
                    null
                }
                else -> null
            }
        }
        action?.let(::sendIntent)
    }
    private val audioFocusRequest: AudioFocusRequest by lazy {
        AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
            .setAudioAttributes(audioAttributes)
            .setOnAudioFocusChangeListener(audioFocusListener)
            .build()
    }
    private val noisyReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            if (intent.action == AudioManager.ACTION_AUDIO_BECOMING_NOISY && !paused && !idleActive) {
                sendIntent(PlaybackAction.SetPaused(true))
            }
        }
    }

    private var hasAudioFocus: Boolean = false
    private var resumeOnFocusGain: Boolean = false
    private var ducked: Boolean = false
    private var noisyReceiverRegistered: Boolean = false

    @Volatile private var idleActive: Boolean = true
    @Volatile private var paused: Boolean = true
    private var timePos: Double = 0.0
    private var duration: Double = 0.0
    @Volatile private var containerFps: Double = 0.0
    private var publishedPos: Double = 0.0
    private var publishedAtMs: Long = 0L
    private val mpvSocket: File by lazy { File(filesDir, MPV_SOCKET_NAME) }

    private val mpvObserver = object : MPVLib.EventObserver {
        override fun eventProperty(property: String, value: Boolean) {
            when (property) {
                "pause" -> {
                    paused = value
                    if (!value && !idleActive) {
                        ensureAudioFocus()
                    }
                    publishPlaybackState()
                }
                "idle-active" -> {
                    idleActive = value
                    if (value) {
                        paused = true
                        timePos = 0.0
                        duration = 0.0
                        containerFps = 0.0
                        applyFrameRate()
                        abandonAudioFocus()
                        publishPlaybackState()
                        publishMetadata(null)
                    } else {
                        if (!paused) {
                            ensureAudioFocus()
                        }
                        publishPlaybackState()
                    }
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
                "container-fps" -> {
                    containerFps = value
                    applyFrameRate()
                }
            }
        }

        override fun eventProperty(property: String, value: String) {
            if (property == "media-title") publishMetadata(value)
        }
    }

    /** The binder a bound Activity receives to manage its video surface. */
    inner class LocalBinder : Binder() {
        fun attachSurface(surface: Surface) = this@MpvService.attachSurface(surface)
        fun resizeSurface(width: Int, height: Int) = this@MpvService.resizeSurface(width, height)
        fun detachSurface() = this@MpvService.detachSurface()
    }

    override fun onCreate() {
        super.onCreate()
        registerNoisyReceiver()
        // The client retries until the daemon's socket is up.
        ctrlClient = CtrlClient(CtrlClient.socketFileFor(filesDir), appVersion()).also { it.start() }
        createMediaSession()
        daemonExecutor.execute { initializeMpv() }
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        try {
            startAsForeground()
        } catch (error: IllegalStateException) {
            Log.w(TAG, "foreground start refused", error)
            return START_NOT_STICKY
        } catch (error: SecurityException) {
            Log.w(TAG, "foreground start refused", error)
            return START_NOT_STICKY
        }
        startDaemon()
        startSnapclient()
        return START_STICKY
    }

    /**
     * Creates and starts the snapclient runner. `onStartCommand` can run more
     * than once, also for a boot start, so the runner is made only once.
     */
    private fun startSnapclient() {
        if (snapclientRunner != null) return
        Snapclient.init(this)
        val runner = SnapclientRunner(this)
        snapclientRunner = runner
        runner.start()
    }

    override fun onBind(intent: Intent?): IBinder = LocalBinder()

    override fun onDestroy() {
        if (noisyReceiverRegistered) {
            unregisterReceiver(noisyReceiver)
            noisyReceiverRegistered = false
        }
        abandonAudioFocus()
        ctrlClient?.close()
        ctrlClient = null
        mediaSession?.release()
        mediaSession = null
        // The runner kills libsnapclient.so, joins its reader thread, and
        // releases the wake and Wi-Fi locks.
        snapclientRunner?.stop()
        snapclientRunner = null
        // One ordered teardown path: stop and join the daemon before the
        // libmpv instance it may still be driving is destroyed.
        daemonExecutor.execute {
            val status = MbvBridge.stopDaemon()
            Log.i(TAG, "daemon stopped: $status")
            attachedSurface = null
            mpv?.destroy()
            mpv = null
        }
        daemonExecutor.shutdown()
        super.onDestroy()
    }

    /**
     * Attaches the Activity's surface and enables video output; audio keeps
     * advancing after [detachSurface] and re-attaching resumes video without
     * touching the playback position.
     */
    fun attachSurface(surface: Surface) {
        runOnDaemonThread {
            attachedSurface = surface
            mpv?.attachSurface(surface)
            mpv?.setPropertyString("force-window", "yes")
            mpv?.setPropertyString("vo", VIDEO_OUTPUT)
            mpv?.setPropertyString("vid", "auto")
            applyFrameRate()
        }
    }

    /**
     * Reports the `SurfaceView` dimensions to `libmpv`'s Android GPU context
     * and refreshes the display FPS hint after surface or mode changes.
     */
    fun resizeSurface(width: Int, height: Int) {
        if (width <= 0 || height <= 0) return
        runOnDaemonThread {
            mpv?.setPropertyString("android-surface-size", "${width}x$height")
            displayRefreshRate()?.let { fps ->
                mpv?.setPropertyString("display-fps-override", fps.toString())
            }
        }
    }

    /**
     * Disables video output before detaching the `Surface`, preventing EGL
     * rendering into a destroyed `ANativeWindow` while keeping audio playing.
     */
    fun detachSurface() {
        runOnDaemonThread {
            resetSurfaceFrameRate(attachedSurface)
            attachedSurface = null
            mpv?.setPropertyString("vid", "no")
            mpv?.setPropertyString("vo", "null")
            mpv?.setPropertyString("force-window", "no")
            mpv?.detachSurface()
        }
    }

    private fun initializeMpv() {
        caBundlePath = CaBundleExporter.export(this)
        createMpv()
    }

    private fun createMpv() {
        val created = MPVLib.create(applicationContext)
        if (created == null) {
            Log.e(TAG, "MPVLib.create returned null; playback is unavailable")
            return
        }
        val mpv = created
        val mpvConfigDir = File(filesDir, MPV_CONFIG_DIR_NAME).apply { mkdirs() }
        val mpvCacheDir = File(cacheDir, MPV_CACHE_DIR_NAME).apply { mkdirs() }
        ensureFontsConf(mpvConfigDir)

        mpv.setOptionString("input-ipc-server", mpvSocket.absolutePath)
        mpv.setOptionString("config", "yes")
        mpv.setOptionString("config-dir", mpvConfigDir.absolutePath)
        mpv.setOptionString("gpu-shader-cache-dir", mpvCacheDir.absolutePath)
        mpv.setOptionString("icc-cache-dir", mpvCacheDir.absolutePath)
        mpv.setOptionString("tls-verify", "yes")
        caBundlePath?.let { mpv.setOptionString("tls-ca-file", it) }

        // Start with video output disabled until the Activity supplies a live
        // `Surface` via `attachSurface`, so boot/background runs never fail VO
        // initialization without a window.
        mpv.setOptionString("profile", "fast")
        mpv.setOptionString("idle", "yes")
        mpv.setOptionString("force-window", "no")
        mpv.setOptionString("vo", "null")
        mpv.setOptionString("vid", "no")
        mpv.setOptionString("gpu-context", "android")
        mpv.setOptionString("opengl-es", "yes")
        mpv.setOptionString("hwdec", HWDEC_POLICY)
        mpv.setOptionString("hwdec-codecs", HWDEC_CODECS)
        displayRefreshRate()?.let { fps ->
            mpv.setOptionString("display-fps-override", fps.toString())
        }

        mpv.setOptionString("ao", AUDIO_OUTPUT)
        mpv.setOptionString("audio-set-media-role", "yes")
        mpv.setOptionString("gapless-audio", "weak")

        mpv.setOptionString("cache", "yes")
        mpv.setOptionString("cache-pause-initial", "yes")
        mpv.setOptionString("demuxer-max-bytes", DEMUXER_MAX_BYTES)
        mpv.setOptionString("demuxer-max-back-bytes", DEMUXER_MAX_BACK_BYTES)

        mpv.setOptionString("sub-scale-with-window", "yes")
        mpv.setOptionString("sub-use-margins", "no")
        mpv.setOptionString("save-position-on-quit", "no")
        mpv.setOptionString("ytdl", "no")

        mpv.init()
        // No surface is attached yet (for example after a boot start), so
        // video output stays off until the Activity attaches one.
        mpv.setPropertyString("vid", "no")

        val audioSessionId = audioManager.generateAudioSessionId()
        if (audioSessionId != AudioManager.ERROR) {
            mpv.setPropertyInt("audiotrack-session-id", audioSessionId)
            mpv.setPropertyInt("aaudio-session-id", audioSessionId)
        }

        for ((property, format) in OBSERVED_PROPERTIES) {
            mpv.observeProperty(property, format)
        }
        mpv.addObserver(mpvObserver)
        this.mpv = mpv
    }

    /**
     * Writes a minimal fontconfig file into [mpvConfigDir] so `libass` finds
     * Android's system fonts and uses a writable cache directory for text
     * subtitles.
     */
    private fun ensureFontsConf(mpvConfigDir: File) {
        val fontsConf = File(mpvConfigDir, "fonts.conf")
        if (fontsConf.exists()) return
        val fontCacheDir = File(cacheDir, "fontconfig").apply { mkdirs() }
        val xml =
            """
            <fontconfig>
                <dir>/system/fonts/</dir>
                <dir>/product/fonts/</dir>
                <cachedir>${fontCacheDir.absolutePath}</cachedir>
                <alias>
                    <family>serif</family>
                    <prefer><family>Noto Serif</family></prefer>
                </alias>
                <alias>
                    <family>sans-serif</family>
                    <prefer>
                        <family>Roboto</family>
                        <family>Noto Sans</family>
                    </prefer>
                </alias>
                <alias>
                    <family>monospace</family>
                    <prefer><family>Droid Sans Mono</family></prefer>
                </alias>
            </fontconfig>
            """.trimIndent()
        try {
            fontsConf.writeText(xml)
        } catch (error: Exception) {
            Log.w(TAG, "could not write fonts.conf", error)
        }
    }

    private fun displayRefreshRate(): Float? {
        val displayManager = getSystemService(DisplayManager::class.java)
        val rate = displayManager?.getDisplay(Display.DEFAULT_DISPLAY)?.mode?.refreshRate ?: 0f
        return if (rate > 0f) rate else null
    }

    /**
     * Hints the active video's frame rate to SurfaceFlinger on Android 11+
     * (API 30+) for seamless refresh-rate matching without judder.
     */
    private fun applyFrameRate() {
        val surface = attachedSurface ?: return
        val fps = if (idleActive || containerFps <= 0.0) 0f else containerFps.toFloat()
        setSurfaceFrameRate(surface, fps)
    }

    private fun resetSurfaceFrameRate(surface: Surface?) {
        if (surface != null) {
            setSurfaceFrameRate(surface, 0f)
        }
    }

    private fun setSurfaceFrameRate(surface: Surface, fps: Float) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R || !surface.isValid) return
        val compatibility = if (fps > 0f) {
            Surface.FRAME_RATE_COMPATIBILITY_FIXED_SOURCE
        } else {
            Surface.FRAME_RATE_COMPATIBILITY_DEFAULT
        }
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                surface.setFrameRate(fps, compatibility, Surface.CHANGE_FRAME_RATE_ONLY_IF_SEAMLESS)
            } else {
                surface.setFrameRate(fps, compatibility)
            }
        } catch (error: IllegalStateException) {
            Log.d(TAG, "surface frame rate hint skipped", error)
        }
    }

    private fun setDucked(shouldDuck: Boolean) {
        if (ducked == shouldDuck) return
        ducked = shouldDuck
        val gainDb = if (shouldDuck) DUCK_VOLUME_GAIN_DB else 0.0
        runOnDaemonThread { mpv?.setPropertyDouble("volume-gain", gainDb) }
    }

    private fun ensureAudioFocus() {
        val denied = synchronized(audioFocusLock) {
            if (hasAudioFocus) return
            val result = audioManager.requestAudioFocus(audioFocusRequest)
            if (result == AudioManager.AUDIOFOCUS_REQUEST_GRANTED) {
                hasAudioFocus = true
                setDucked(false)
                false
            } else {
                true
            }
        }
        if (denied) {
            sendIntent(PlaybackAction.SetPaused(true))
        }
    }

    private fun abandonAudioFocus() {
        synchronized(audioFocusLock) {
            resumeOnFocusGain = false
            setDucked(false)
            if (!hasAudioFocus) return
            audioManager.abandonAudioFocusRequest(audioFocusRequest)
            hasAudioFocus = false
        }
    }

    private fun registerNoisyReceiver() {
        val filter = IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            registerReceiver(noisyReceiver, filter, Context.RECEIVER_NOT_EXPORTED)
        } else {
            @Suppress("UnspecifiedRegisterReceiverFlag")
            registerReceiver(noisyReceiver, filter)
        }
        noisyReceiverRegistered = true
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
        runOnDaemonThread {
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

    private fun runOnDaemonThread(block: () -> Unit) {
        try {
            daemonExecutor.execute(block)
        } catch (error: RejectedExecutionException) {
            Log.w(TAG, "service is stopping; ignored worker task", error)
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
        val contentIntent = PendingIntent.getActivity(
            this,
            0,
            Intent(this, MainActivity::class.java),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        return Notification.Builder(this, CHANNEL_ID)
            .setSmallIcon(android.R.drawable.ic_media_play)
            .setContentTitle("mbvd")
            .setContentIntent(contentIntent)
            .setOngoing(true)
            .build()
    }

    private fun extrapolatedPos(): Double {
        if (paused || idleActive) return publishedPos
        return publishedPos + (SystemClock.elapsedRealtime() - publishedAtMs) / 1000.0
    }

    private fun publishPlaybackState() {
        publishedPos = timePos
        publishedAtMs = SystemClock.elapsedRealtime()
        val state = when {
            idleActive -> PlaybackState.STATE_STOPPED
            paused -> PlaybackState.STATE_PAUSED
            else -> PlaybackState.STATE_PLAYING
        }
        val actions = PlaybackState.ACTION_PLAY or
            PlaybackState.ACTION_PAUSE or
            PlaybackState.ACTION_PLAY_PAUSE or
            PlaybackState.ACTION_STOP or
            PlaybackState.ACTION_SKIP_TO_NEXT or
            PlaybackState.ACTION_SKIP_TO_PREVIOUS or
            PlaybackState.ACTION_SEEK_TO
        val playbackState = PlaybackState.Builder()
            .setState(
                state,
                if (idleActive) 0L else (timePos * 1000).toLong(),
                if (paused || idleActive) 0f else 1f,
            )
            .setActions(actions)
            .build()
        mediaSession?.setPlaybackState(playbackState)
    }

    private fun publishMetadata(title: String?) {
        val builder = MediaMetadata.Builder()
        if (title != null) builder.putString(MediaMetadata.METADATA_KEY_TITLE, title)
        if (duration > 0.0) {
            builder.putLong(
                MediaMetadata.METADATA_KEY_DURATION,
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
        private const val DUCK_VOLUME_GAIN_DB = -12.0
        private const val MPV_SOCKET_NAME = "mpv.sock"
        private const val MPV_CONFIG_DIR_NAME = "mpv"
        private const val MPV_CACHE_DIR_NAME = "mpv"
        internal const val CONFIG_DIR_NAME = "config"
        internal const val STATE_DIR_NAME = "state"
        // `vo=gpu` + `mediacodec-copy` avoids the NVIDIA Shield Tegra GLES
        // external-sampler purple-screen bug in `vo=gpu-next` + zero-copy
        // `mediacodec` while keeping hardware MediaCodec decoding and accurate
        // 10-bit/HDR color-space handling.
        private const val VIDEO_OUTPUT = "gpu"
        private const val AUDIO_OUTPUT = "audiotrack,opensles"
        private const val HWDEC_POLICY = "mediacodec-copy"
        private const val HWDEC_CODECS = "h264,hevc,mpeg4,mpeg2video,vp8,vp9,av1"
        private const val DEMUXER_MAX_BYTES = "64MiB"
        private const val DEMUXER_MAX_BACK_BYTES = "32MiB"

        /** The playback state `MediaSession` and TV hooks mirror, as mpv properties. */
        val OBSERVED_PROPERTIES = mapOf(
            "pause" to MPVLib.MpvFormat.MPV_FORMAT_FLAG,
            "idle-active" to MPVLib.MpvFormat.MPV_FORMAT_FLAG,
            "time-pos" to MPVLib.MpvFormat.MPV_FORMAT_DOUBLE,
            "duration" to MPVLib.MpvFormat.MPV_FORMAT_DOUBLE,
            "container-fps" to MPVLib.MpvFormat.MPV_FORMAT_DOUBLE,
            "media-title" to MPVLib.MpvFormat.MPV_FORMAT_STRING,
        )
    }
}
