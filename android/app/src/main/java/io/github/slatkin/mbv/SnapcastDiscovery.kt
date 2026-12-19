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
 * The state is guarded by [lock], because [start] and [stop] run on the
 * caller's thread while the listeners run on the main thread. Every [start]
 * takes a new [generation] and a new [NsdManager.DiscoveryListener]: NSD frees
 * a listener only when `onDiscoveryStopped` arrives, so a start that reuses the
 * listener of a stop that is still in flight fails with
 * `IllegalArgumentException`. A callback or a resolve result of an older
 * generation is ignored, so it changes nothing.
 *
 * The lock is never held across a call to [NsdManager] or to [onServer]: the
 * code copies what it needs under the lock and acts on the copy.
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
    private val mainHandler = Handler(Looper.getMainLooper())
    private val mainExecutor = Executor { command -> mainHandler.post(command) }

    private val lock = Any()
    private val pending = ArrayDeque<NsdServiceInfo>()
    private val infoCallbacks = mutableListOf<NsdManager.ServiceInfoCallback>()

    // The listener of the running session, or null. [stop] must pass this exact
    // object to [NsdManager.stopServiceDiscovery].
    private var listener: NsdManager.DiscoveryListener? = null
    private var resolving = false
    private var started = false
    private var reported = false
    private var generation = 0

    /**
     * Starts discovery with a new listener, so that it cannot collide with a
     * stop that NSD did not finish yet. Does nothing when discovery already
     * runs.
     */
    fun start() {
        val next = synchronized(lock) {
            if (started) return
            started = true
            reported = false
            resolving = false
            generation++
            newDiscoveryListener(generation).also { listener = it }
        }
        try {
            nsd.discoverServices(SERVICE_TYPE, NsdManager.PROTOCOL_DNS_SD, next)
        } catch (error: IllegalArgumentException) {
            Log.e(TAG, "could not start discovery", error)
            synchronized(lock) {
                if (listener === next) {
                    listener = null
                    started = false
                }
            }
        }
    }

    /**
     * Stops discovery and releases the NSD listeners. Does nothing when
     * discovery does not run. A legacy resolve that is still in flight is not
     * cancelled, but its result belongs to the old generation and is ignored.
     */
    fun stop() {
        // The callbacks are made on API 34 and higher only, so this list is
        // empty below that version.
        val (current, callbacks) = synchronized(lock) {
            if (!started) return
            started = false
            reported = false
            resolving = false
            generation++
            pending.clear()
            val copy = infoCallbacks.toList()
            infoCallbacks.clear()
            val discoveryListener = listener
            listener = null
            discoveryListener to copy
        }
        if (current != null) {
            try {
                nsd.stopServiceDiscovery(current)
            } catch (error: IllegalArgumentException) {
                Log.w(TAG, "could not stop discovery", error)
            }
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            for (callback in callbacks) {
                try {
                    nsd.unregisterServiceInfoCallback(callback)
                } catch (error: IllegalArgumentException) {
                    Log.w(TAG, "could not unregister a service info callback", error)
                }
            }
        }
    }

    /** True when [gen] is the generation of the running session. */
    private fun isCurrent(gen: Int): Boolean =
        synchronized(lock) { gen == generation && started }

    /**
     * Makes the listener of one session. Every callback drops its result when
     * the session that made it is gone.
     */
    private fun newDiscoveryListener(gen: Int): NsdManager.DiscoveryListener =
        object : NsdManager.DiscoveryListener {
            override fun onDiscoveryStarted(serviceType: String) {
                if (!isCurrent(gen)) return
                Log.i(TAG, "discovery started for $serviceType")
            }

            override fun onServiceFound(serviceInfo: NsdServiceInfo) {
                if (!isCurrent(gen)) return
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
                    registerInfoCallback(gen, serviceInfo)
                    return
                }
                synchronized(lock) {
                    if (gen != generation || !started || reported) return
                    pending.addLast(serviceInfo)
                }
                resolveNext()
            }

            override fun onServiceLost(serviceInfo: NsdServiceInfo) = Unit

            override fun onDiscoveryStopped(serviceType: String) {
                if (!isCurrent(gen)) return
                Log.i(TAG, "discovery stopped for $serviceType")
            }

            override fun onStartDiscoveryFailed(serviceType: String, errorCode: Int) {
                Log.e(TAG, "discovery could not start for $serviceType: $errorCode")
                synchronized(lock) {
                    if (gen != generation) return
                    started = false
                    listener = null
                }
            }

            override fun onStopDiscoveryFailed(serviceType: String, errorCode: Int) {
                if (!isCurrent(gen)) return
                Log.w(TAG, "discovery could not stop for $serviceType: $errorCode")
            }
        }

    /**
     * API 34 and higher: asks for the address of one service. The callback
     * arrives on the main thread.
     */
    private fun registerInfoCallback(gen: Int, serviceInfo: NsdServiceInfo) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.UPSIDE_DOWN_CAKE) return
        if (!synchronized(lock) { gen == generation && started && !reported }) return
        val callback = object : NsdManager.ServiceInfoCallback {
            override fun onServiceInfoCallbackRegistrationFailed(errorCode: Int) {
                synchronized(lock) { infoCallbacks.remove(this) }
                Log.w(TAG, "could not register a service info callback: $errorCode")
            }

            override fun onServiceUpdated(serviceInfo: NsdServiceInfo) {
                report(serviceInfo, gen)
            }

            override fun onServiceLost() = Unit

            override fun onServiceInfoCallbackUnregistered() = Unit
        }
        synchronized(lock) {
            if (gen != generation || !started || reported) return
            infoCallbacks += callback
        }
        try {
            nsd.registerServiceInfoCallback(serviceInfo, mainExecutor, callback)
        } catch (error: IllegalArgumentException) {
            unregisterInfoCallback(callback)
            Log.w(TAG, "could not resolve ${serviceInfo.serviceName}", error)
            return
        }
        // A stop() in the call above unregistered the callback before it was
        // registered, so it is still registered now. That stop also cleared the
        // list, so [unregisterInfoCallback] would skip it: release it here.
        val stale = synchronized(lock) { gen != generation || !started }
        if (!stale) return
        try {
            nsd.unregisterServiceInfoCallback(callback)
        } catch (error: IllegalArgumentException) {
            Log.w(TAG, "could not unregister a service info callback", error)
        }
    }

    /** Forgets [callback] and unregisters it when it is still registered. */
    private fun unregisterInfoCallback(callback: NsdManager.ServiceInfoCallback) {
        if (!synchronized(lock) { infoCallbacks.remove(callback) }) return
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.UPSIDE_DOWN_CAKE) return
        try {
            nsd.unregisterServiceInfoCallback(callback)
        } catch (error: IllegalArgumentException) {
            Log.w(TAG, "could not unregister a service info callback", error)
        }
    }

    /**
     * Below API 34: resolves the first service in [pending]. It does one
     * resolve at a time, so that the legacy API does not fail with
     * `FAILURE_ALREADY_ACTIVE`.
     */
    private fun resolveNext() {
        val (serviceInfo, gen) = synchronized(lock) {
            if (resolving || reported || !started) return
            val next = pending.removeFirstOrNull() ?: return
            resolving = true
            next to generation
        }
        val listener = object : NsdManager.ResolveListener {
            override fun onResolveFailed(serviceInfo: NsdServiceInfo, errorCode: Int) {
                onLegacyResolveFailed(gen, serviceInfo, errorCode)
            }

            override fun onServiceResolved(serviceInfo: NsdServiceInfo) {
                onLegacyServiceResolved(gen, serviceInfo)
            }
        }
        try {
            nsd.resolveService(serviceInfo, listener)
        } catch (error: IllegalArgumentException) {
            synchronized(lock) { resolving = false }
            Log.w(TAG, "could not resolve ${serviceInfo.serviceName}", error)
        }
    }

    /**
     * Below API 34: NSD reports a service once per discovery session, so a
     * failed resolve loses that server for good unless it is retried. The
     * service goes back to [pending] and is resolved again after
     * [RETRY_DELAY_MILLIS].
     */
    private fun onLegacyResolveFailed(gen: Int, serviceInfo: NsdServiceInfo, errorCode: Int) {
        synchronized(lock) {
            if (gen != generation || !started) return
            resolving = false
            pending.addFirst(serviceInfo)
        }
        Log.w(TAG, "could not resolve ${serviceInfo.serviceName}: $errorCode, retrying")
        mainHandler.postDelayed({ resolveNext() }, RETRY_DELAY_MILLIS)
    }

    private fun onLegacyServiceResolved(gen: Int, serviceInfo: NsdServiceInfo) {
        synchronized(lock) {
            if (gen != generation) return
            resolving = false
        }
        if (!report(serviceInfo, gen)) resolveNext()
    }

    /**
     * Reports [serviceInfo] when it belongs to [gen], has an address, and no
     * server was reported yet. Returns true when the server was reported.
     */
    private fun report(serviceInfo: NsdServiceInfo, gen: Int): Boolean {
        val host = serviceInfo.host?.hostAddress
        val port = serviceInfo.port
        if (host == null || port !in 1..65535) {
            Log.w(TAG, "resolved ${serviceInfo.serviceName} has no usable address")
            return false
        }
        synchronized(lock) {
            if (gen != generation || !started || reported) return false
            reported = true
            pending.clear()
        }
        Log.i(TAG, "found server at $host:$port")
        onServer(host, port)
        return true
    }

    private companion object {
        const val TAG = "mbv"

        /** The Snapcast server service type for DNS-SD. */
        const val SERVICE_TYPE = "_snapcast._tcp."

        /** The delay before a failed resolve is tried again. */
        const val RETRY_DELAY_MILLIS = 2_000L
    }
}
