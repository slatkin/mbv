package io.github.slatkin.mbvspike

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.Service
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Binder
import android.os.Build
import android.os.IBinder
import android.util.Log
import android.view.Surface
import dev.jdtech.mpv.MPVLib
import java.io.File

/**
 * Player owner of the spike: the only [MPVLib] instance lives here.
 *
 * Bound by `ProbeActivity` for the surface and started (foreground) through adb
 * for the D5 probes, so it is both a bound and a started service.
 */
class MpvService : Service() {

    /** Local binder for in-process clients; hands out the mpv instance. */
    inner class LocalBinder : Binder() {
        val mpv: MPVLib
            get() = this@MpvService.mpv

        fun attachSurface(surface: Surface) = this@MpvService.attachSurface(surface)

        fun detachSurface() = this@MpvService.detachSurface()
    }

    lateinit var mpv: MPVLib
        private set

    private val binder = LocalBinder()

    /** Whether the Activity is bound right now; the video probe reports it (design D6.1). */
    private var activityBound = false

    /**
     * The window arrived: hand mpv its surface, then let video pick a track (design D4).
     */
    fun attachSurface(surface: Surface) {
        mpv.attachSurface(surface)
        mpv.setPropertyString("vid", "auto")
    }

    /**
     * The window is gone: drop the surface first, then disable video so audio keeps
     * playing with no window (design D4).
     */
    fun detachSurface() {
        mpv.detachSurface()
        mpv.setPropertyString("vid", "no")
    }

    override fun onCreate() {
        super.onCreate()
        startForegroundWithType()
        createMpv()
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        when (intent?.action) {
            ACTION_PLAY -> intent.getStringExtra(EXTRA_URL)?.let { url ->
                mpv.command(arrayOf("loadfile", url))
            }

            ACTION_PROBE_IPC -> {
                probeVideo()
                probeIpc()
            }
        }
        return START_STICKY
    }

    override fun onBind(intent: Intent?): IBinder {
        activityBound = true
        return binder
    }

    override fun onUnbind(intent: Intent?): Boolean {
        activityBound = false
        return super.onUnbind(intent)
    }

    override fun onDestroy() {
        if (::mpv.isInitialized) {
            mpv.destroy()
        }
        super.onDestroy()
    }

    private fun startForegroundWithType() {
        val manager = getSystemService(NotificationManager::class.java)
        manager.createNotificationChannel(
            NotificationChannel(CHANNEL_ID, CHANNEL_NAME, NotificationManager.IMPORTANCE_LOW),
        )
        val notification = Notification.Builder(this, CHANNEL_ID)
            .setSmallIcon(android.R.drawable.ic_media_play)
            .setContentTitle(CHANNEL_NAME)
            .setOngoing(true)
            .build()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            startForeground(
                NOTIFICATION_ID,
                notification,
                ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK,
            )
        } else {
            startForeground(NOTIFICATION_ID, notification)
        }
    }

    /**
     * Probe 1 (design D6.1): reads `vo-configured` and `hwdec-current` over the IPC socket.
     * PASS when a video output is configured; the detail carries `hwdec-current` and
     * whether the Activity is bound.
     */
    private fun probeVideo() {
        val probe = IpcProbe(socketPath())
        try {
            val configured = probe.getProperty("vo-configured").optBoolean("data", false)
            val hwdec = probe.getProperty("hwdec-current").optString("data", UNAVAILABLE)
            SpikeLog.probe(
                "video",
                configured,
                "hwdec-current=$hwdec activity-bound=$activityBound",
            )
        } catch (e: Exception) {
            SpikeLog.probe("video", false, "${e.javaClass.simpleName}: ${e.message}")
        }
    }

    /**
     * Probe 2 (design D6.2): asks mpv for its version over the IPC socket. PASS when the
     * reply's `error` is `success`; the detail carries the reply.
     */
    private fun probeIpc() {
        val probe = IpcProbe(socketPath())
        try {
            val reply = probe.getProperty("mpv-version")
            SpikeLog.probe("ipc", reply.optString("error") == IPC_SUCCESS, reply.toString())
        } catch (e: Exception) {
            SpikeLog.probe("ipc", false, "${e.javaClass.simpleName}: ${e.message}")
        }
    }

    private fun socketPath(): String = File(filesDir, SOCKET_NAME).absolutePath

    private fun createMpv() {
        mpv = requireNotNull(MPVLib.create(applicationContext)) { "MPVLib.create returned null" }
        mpv.setOptionString("input-ipc-server", socketPath())
        mpv.setOptionString("idle", "yes")
        mpv.setOptionString("vo", "gpu")
        mpv.setOptionString("gpu-context", "android")
        mpv.setOptionString("hwdec", "mediacodec")
        mpv.setOptionString("ao", "audiotrack")
        mpv.init()
    }

    private companion object {
        const val CHANNEL_ID = "mpv"
        const val CHANNEL_NAME = "mpv"
        const val NOTIFICATION_ID = 1
        const val SOCKET_NAME = "mpv.sock"

        /** D5 intent action: load [EXTRA_URL]. */
        const val ACTION_PLAY = "io.github.slatkin.mbvspike.PLAY"

        /** D5 intent action: run probes 1 and 2 (design D6). */
        const val ACTION_PROBE_IPC = "io.github.slatkin.mbvspike.PROBE_IPC"

        const val EXTRA_URL = "url"

        const val IPC_SUCCESS = "success"
        const val UNAVAILABLE = "unavailable"
    }
}

/**
 * The one place the spike's probe lines are formatted (design D6): tag `mbvspike` and
 * the format `SPIKE <probe>: <PASS|FAIL> <detail>`. It sits at file scope so the later
 * probe sites and `BootReceiver` can call it without a second logger.
 */
internal object SpikeLog {
    private const val TAG = "mbvspike"

    fun probe(name: String, pass: Boolean, detail: String) {
        Log.i(TAG, "SPIKE $name: ${if (pass) "PASS" else "FAIL"} $detail")
    }
}
