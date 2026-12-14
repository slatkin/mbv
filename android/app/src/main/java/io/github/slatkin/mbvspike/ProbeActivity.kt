package io.github.slatkin.mbvspike

import android.app.Activity
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.ServiceConnection
import android.os.Bundle
import android.os.IBinder
import android.view.SurfaceHolder
import android.view.SurfaceView

/**
 * The spike's window (design D3): one [SurfaceView] and nothing else.
 *
 * The Activity makes no mpv call itself. It binds to [MpvService] and forwards the
 * surface lifecycle to it, so the service stays the single owner of the player.
 */
class ProbeActivity : Activity(), ServiceConnection {

    private lateinit var surfaceView: SurfaceView

    private var binder: MpvService.LocalBinder? = null

    private val surfaceCallback = object : SurfaceHolder.Callback {
        override fun surfaceCreated(holder: SurfaceHolder) {
            binder?.attachSurface(holder.surface)
        }

        override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) = Unit

        override fun surfaceDestroyed(holder: SurfaceHolder) {
            binder?.detachSurface()
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        surfaceView = SurfaceView(this)
        surfaceView.holder.addCallback(surfaceCallback)
        setContentView(surfaceView)
        bindService(Intent(this, MpvService::class.java), this, Context.BIND_AUTO_CREATE)
    }

    override fun onDestroy() {
        surfaceView.holder.removeCallback(surfaceCallback)
        binder = null
        unbindService(this)
        super.onDestroy()
    }

    override fun onServiceConnected(name: ComponentName?, service: IBinder?) {
        val connected = service as MpvService.LocalBinder
        binder = connected
        // The surface may have been created before the binding completed.
        val surface = surfaceView.holder.surface
        if (surface != null && surface.isValid) {
            connected.attachSurface(surface)
        }
    }

    override fun onServiceDisconnected(name: ComponentName?) {
        binder = null
    }
}
