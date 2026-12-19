package io.github.slatkin.mbv

import android.content.Context
import android.net.nsd.NsdManager
import android.net.nsd.NsdServiceInfo
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.util.Log
import java.util.concurrent.Executor

/**
 * Finds a Snapcast server with [NsdManager] by the service type
 * `_snapcast._tcp.` (design D3).
 *
 * Discovery runs only between [start] and [stop]. It reports the first resolved
 * server through [onServer] and ignores the servers found after that; the
 * caller then calls [stop]. When the network has no server, the caller leaves
 * discovery started, so that a server that comes later is found.
 *
 * On API 34 and higher the class resolves a service with
 * [NsdManager.registerServiceInfoCallback]. On lower versions it uses
 * [NsdManager.resolveService] and resolves one service at a time, because that
 * call fails with `FAILURE_ALREADY_ACTIVE` when two resolves overlap.
 *
 * @param context any context. Discovery uses the application context.
 * @param onServer called with the host and the port of the first resolved
 *   server. It can run on the main thread.
 */
class SnapcastDiscovery(
    context: Context,
    private val onServer: (host: String, port: Int) -> Unit,
) {
    private val nsd: NsdManager =
        context.applicationContext.getSystemService(Context.NSD_SERVICE) as NsdManager
    private val mainExecutor = Executor { command -> Handler(Looper.getMainLooper()).post(command) }

    private val pending = ArrayDeque<NsdServiceInfo>()
    private val infoCallbacks = mutableListOf<NsdManager.ServiceInfoCallback>()
    private var resolving = false
    private var started = false
    private var reported = false

    /** Starts discovery. Does nothing when discovery already runs. */
    fun start() {
        if (started) return
        started = true
        reported = false
        try {
            nsd.discoverServices(SERVICE_TYPE, NsdManager.PROTOCOL_DNS_SD, discoveryListener)
        } catch (error: IllegalArgumentException) {
            Log.e(TAG, "could not start discovery", error)
            started = false
        }
    }

    /**
     * Stops discovery and releases the NSD listeners. Does nothing when
     * discovery does not run.
     */
    fun stop() {
        if (!started) return
        started = false
        reported = false
        pending.clear()
        resolving = false
        try {
            nsd.stopServiceDiscovery(discoveryListener)
        } catch (error: IllegalArgumentException) {
            Log.w(TAG, "could not stop discovery", error)
        }
        // The callbacks are made on API 34 and higher only, so this list is
        // empty below that version.
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            for (callback in infoCallbacks) {
                try {
                    nsd.unregisterServiceInfoCallback(callback)
                } catch (error: IllegalArgumentException) {
                    Log.w(TAG, "could not unregister a service info callback", error)
                }
            }
        }
        infoCallbacks.clear()
    }

    private val discoveryListener = object : NsdManager.DiscoveryListener {
        override fun onDiscoveryStarted(serviceType: String) {
            Log.i(TAG, "discovery started for $serviceType")
        }

        override fun onServiceFound(serviceInfo: NsdServiceInfo) {
            if (reported || !started) return
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
                registerInfoCallback(serviceInfo)
            } else {
                pending.addLast(serviceInfo)
                resolveNext()
            }
        }

        override fun onServiceLost(serviceInfo: NsdServiceInfo) = Unit

        override fun onDiscoveryStopped(serviceType: String) {
            Log.i(TAG, "discovery stopped for $serviceType")
        }

        override fun onStartDiscoveryFailed(serviceType: String, errorCode: Int) {
            Log.e(TAG, "discovery could not start for $serviceType: $errorCode")
            started = false
        }

        override fun onStopDiscoveryFailed(serviceType: String, errorCode: Int) {
            Log.w(TAG, "discovery could not stop for $serviceType: $errorCode")
        }
    }

    /**
     * API 34 and higher: asks for the address of one service. The callback
     * arrives on the main thread.
     */
    private fun registerInfoCallback(serviceInfo: NsdServiceInfo) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.UPSIDE_DOWN_CAKE) return
        val callback = object : NsdManager.ServiceInfoCallback {
            override fun onServiceInfoCallbackRegistrationFailed(errorCode: Int) {
                infoCallbacks.remove(this)
                Log.w(TAG, "could not register a service info callback: $errorCode")
            }

            override fun onServiceUpdated(serviceInfo: NsdServiceInfo) {
                report(serviceInfo)
            }

            override fun onServiceLost() = Unit

            override fun onServiceInfoCallbackUnregistered() = Unit
        }
        infoCallbacks += callback
        try {
            nsd.registerServiceInfoCallback(serviceInfo, mainExecutor, callback)
        } catch (error: IllegalArgumentException) {
            infoCallbacks.remove(callback)
            Log.w(TAG, "could not resolve ${serviceInfo.serviceName}", error)
        }
    }

    /**
     * Below API 34: resolves the first service in [pending]. It does one
     * resolve at a time, so that the legacy API does not fail with
     * `FAILURE_ALREADY_ACTIVE`.
     */
    private fun resolveNext() {
        if (resolving || reported || !started) return
        val serviceInfo = pending.removeFirstOrNull() ?: return
        resolving = true
        try {
            nsd.resolveService(serviceInfo, legacyResolveListener)
        } catch (error: IllegalArgumentException) {
            resolving = false
            Log.w(TAG, "could not resolve ${serviceInfo.serviceName}", error)
        }
    }

    private val legacyResolveListener = object : NsdManager.ResolveListener {
        override fun onResolveFailed(serviceInfo: NsdServiceInfo, errorCode: Int) {
            resolving = false
            Log.w(TAG, "could not resolve ${serviceInfo.serviceName}: $errorCode")
            resolveNext()
        }

        override fun onServiceResolved(serviceInfo: NsdServiceInfo) {
            resolving = false
            if (!report(serviceInfo)) resolveNext()
        }
    }

    /**
     * Reports [serviceInfo] when it has an address and no server was reported
     * yet. Returns true when the server was reported.
     */
    private fun report(serviceInfo: NsdServiceInfo): Boolean {
        if (reported) return false
        val host = serviceInfo.host?.hostAddress
        val port = serviceInfo.port
        if (host == null || port !in 1..65535) {
            Log.w(TAG, "resolved ${serviceInfo.serviceName} has no usable address")
            return false
        }
        reported = true
        pending.clear()
        Log.i(TAG, "found server at $host:$port")
        onServer(host, port)
        return true
    }

    private companion object {
        const val TAG = "mbv"

        /** The Snapcast server service type for DNS-SD. */
        const val SERVICE_TYPE = "_snapcast._tcp."
    }
}
