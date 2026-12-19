package io.github.slatkin.mbv

import android.content.Context
import android.content.SharedPreferences
import android.util.Log
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import java.util.UUID

/**
 * The server that the user saved for the snapclient (design D3).
 *
 * @property host the host name or IP address. Empty when the user saved no server.
 * @property port the TCP port of the Snapcast server. Defaults to 1704.
 */
data class SavedServer(val host: String, val port: Int)

/**
 * The `snapclient` [SharedPreferences] store: the saved server and the
 * snapclient identity (design D3).
 *
 * The store lives in a private file named `snapclient`. It keeps:
 *
 * - `host`: the saved host, empty when the user saved nothing;
 * - `port`: the saved port, default 1704;
 * - `hostId`: a random UUID that the app makes one time at first use. It is the
 *   snapclient identity, and it does not change.
 *
 * The saved host and port are also one [StateFlow], so that the Settings screen
 * and the web page see the same value (design D5).
 *
 * @param context any context. The store uses the application context.
 * @param onChanged called after every [save] and [clear] that changes the store.
 */
class SnapclientSettings(
    context: Context,
    private val onChanged: () -> Unit = {},
) {
    private val prefs: SharedPreferences =
        context.applicationContext.getSharedPreferences(FILE_NAME, Context.MODE_PRIVATE)

    private val _saved = MutableStateFlow(read())
    private val identityLock = Any()

    /** The saved server. `host` is empty when the user saved no server. */
    val saved: StateFlow<SavedServer> = _saved.asStateFlow()

    /** The host name or IP address of the saved server, or empty. */
    val host: String get() = saved.value.host

    /** The port of the saved server, or [DEFAULT_PORT]. */
    val port: Int get() = saved.value.port

    /**
     * The snapclient identity. The value is made at first use and then stays
     * the same for the life of the installation.
     */
    val hostId: String
        get() = prefs.getString(KEY_HOST_ID, null) ?: synchronized(identityLock) {
            prefs.getString(KEY_HOST_ID, null) ?: UUID.randomUUID().toString().also { made ->
                prefs.edit().putString(KEY_HOST_ID, made).apply()
                Log.i(TAG, "made snapclient host id $made")
            }
        }

    /**
     * Saves [host] and [port], and updates [saved]. A blank [host] is the same
     * as [clear]. A [port] outside 1-65535 becomes [DEFAULT_PORT].
     */
    fun save(host: String, port: Int) {
        val cleanHost = host.trim()
        if (cleanHost.isEmpty()) {
            clear()
            return
        }
        val cleanPort = if (port in 1..65535) port else DEFAULT_PORT
        prefs.edit().putString(KEY_HOST, cleanHost).putInt(KEY_PORT, cleanPort).apply()
        _saved.value = SavedServer(cleanHost, cleanPort)
        onChanged()
    }

    /** Removes the saved server and updates [saved]. The identity does not change. */
    fun clear() {
        val wasSaved = _saved.value.host.isNotEmpty() || prefs.contains(KEY_HOST)
        prefs.edit().remove(KEY_HOST).remove(KEY_PORT).apply()
        _saved.value = SavedServer("", DEFAULT_PORT)
        if (wasSaved) onChanged()
    }

    private fun read(): SavedServer =
        SavedServer(prefs.getString(KEY_HOST, "").orEmpty(), prefs.getInt(KEY_PORT, DEFAULT_PORT))

    private companion object {
        const val TAG = "mbv"
        const val FILE_NAME = "snapclient"
        const val KEY_HOST = "host"
        const val KEY_PORT = "port"
        const val KEY_HOST_ID = "hostId"

        /** The Snapcast server default port. */
        const val DEFAULT_PORT = 1704
    }
}

/**
 * The state of the snapclient process (design D4).
 *
 * @see Snapclient.status
 */
sealed interface SnapclientStatus {
    /** There is no server: the user saved no host and discovery found none. */
    object NoServer : SnapclientStatus

    /** The process runs for [server], but the server did not answer the Hello yet. */
    data class Connecting(val server: String) : SnapclientStatus

    /** The process runs for [server] and the server answered the Hello. */
    data class Connected(val server: String) : SnapclientStatus
}

/**
 * The app-wide holder of the snapclient state (design D5).
 *
 * It connects the runner, the screens, and the web server: [MpvService] writes
 * [status], the screens collect it, and the web server reads and writes through
 * [settings]. This follows the pattern of [MbvBridge], so no binder is needed.
 */
object Snapclient {
    /**
     * The state of the snapclient process. The runner writes it; screens and the
     * web server read it. It starts at [SnapclientStatus.NoServer].
     */
    val status = MutableStateFlow<SnapclientStatus>(SnapclientStatus.NoServer)

    private var instance: SnapclientSettings? = null
    // Set by a runner thread and read by [settingsChanged] and by the teardown
    // of another runner, so the writes must be visible across threads.
    @Volatile
    private var onSettingsChanged: (() -> Unit)? = null

    /**
     * The saved-server store. Throws [IllegalStateException] when [init] did not
     * run yet.
     */
    val settings: SnapclientSettings
        get() = instance ?: error("Snapclient.init() was not called")

    /**
     * Creates [settings] for [context]. It is safe to call this more than once:
     * the first call wins and the later calls do nothing.
     */
    fun init(context: Context) {
        if (instance != null) return
        synchronized(this) {
            if (instance == null) {
                instance = SnapclientSettings(context.applicationContext) { settingsChanged() }
            }
        }
    }

    /**
     * Sets the listener that [settingsChanged] notifies. The runner uses this to
     * restart the process for a new server. Pass null to remove the listener.
     */
    fun setOnSettingsChanged(listener: (() -> Unit)?) {
        onSettingsChanged = listener
    }

    /**
     * Clears the listener set by [setOnSettingsChanged] only when it is still
     * [listener]. The stop of a runner is asynchronous, so it can finish after
     * a new runner installed its own listener, which must stay installed.
     */
    fun clearOnSettingsChanged(listener: () -> Unit) {
        if (onSettingsChanged === listener) onSettingsChanged = null
    }

    /**
     * Tells the listener that the selected server can have changed: the user
     * saved or cleared a server, or discovery found one.
     */
    fun settingsChanged() {
        onSettingsChanged?.invoke()
    }
}
