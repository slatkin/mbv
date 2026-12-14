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
        return START_STICKY
    }

    override fun onBind(intent: Intent?): IBinder {
        return binder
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

    private fun createMpv() {
        mpv = requireNotNull(MPVLib.create(applicationContext)) { "MPVLib.create returned null" }
        mpv.setOptionString("input-ipc-server", File(filesDir, SOCKET_NAME).absolutePath)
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
    }
}
