package io.github.slatkin.mbv

import org.json.JSONException
import org.json.JSONObject

/**
 * The `/api/snapclient` request handler of [SetupWebServer] (design D6).
 *
 * It converts between the JSON of the setup page and the saved server and the
 * process state of [Snapclient], so that the HTTP class knows no snapclient
 * types.
 */
object SnapclientWebHandler {
    /**
     * Answers one `/api/snapclient` request.
     *
     * @param request the JSON body of a POST, or null for a GET.
     * @return the JSON object `{"host","port","status","server"}`. `status` is
     *   `connected`, `connecting`, or `noServer`, and `server` is the
     *   `host:port` in use, or empty.
     * @throws SetupWebBadRequest when [request] is malformed, or when it asks
     *   for a port outside 1-65535. The state does not change in that case.
     */
    fun handle(request: String?): String {
        if (request != null) apply(request)
        return stateJson()
    }

    /** Applies the mutation that [request] asks for. */
    private fun apply(request: String) {
        val body = try {
            JSONObject(request)
        } catch (_: JSONException) {
            throw SetupWebBadRequest("Request body is not a JSON object")
        }
        when (body.optString("op")) {
            OP_SAVE -> save(body)
            OP_CLEAR -> Snapclient.settings.clear()
            else -> throw SetupWebBadRequest("Unknown op")
        }
    }

    /** Saves the host and port of [body]. An empty host clears the saved server. */
    private fun save(body: JSONObject) {
        val host = body.optString("host").trim()
        if (host.isEmpty()) {
            Snapclient.settings.clear()
            return
        }
        Snapclient.settings.save(host, port(body))
    }

    /** Reads the port of [body]; a body with no port gives [DEFAULT_PORT]. */
    private fun port(body: JSONObject): Int {
        val raw = body.opt("port")
        if (raw == null || raw == JSONObject.NULL) return DEFAULT_PORT
        val text = raw.toString().trim()
        if (text.isEmpty()) return DEFAULT_PORT
        val value = text.toIntOrNull() ?: throw SetupWebBadRequest("Port must be a number")
        if (value !in 1..65535) throw SetupWebBadRequest("Port must be 1 to 65535")
        return value
    }

    /** The saved server and the process state as the JSON that both routes return. */
    private fun stateJson(): String {
        val saved = Snapclient.settings.saved.value
        val status = Snapclient.status.value
        val server = when (status) {
            is SnapclientStatus.Connected -> status.server
            is SnapclientStatus.Connecting -> status.server
            is SnapclientStatus.NoServer -> ""
        }
        val statusName = when (status) {
            is SnapclientStatus.Connected -> "connected"
            is SnapclientStatus.Connecting -> "connecting"
            is SnapclientStatus.NoServer -> "noServer"
        }
        return JSONObject()
            .put("host", saved.host)
            .put("port", saved.port)
            .put("status", statusName)
            .put("server", server)
            .toString()
    }

    /** The Snapcast server default port, the same as in `SnapclientSettings`. */
    private const val DEFAULT_PORT = 1704
    private const val OP_SAVE = "save"
    private const val OP_CLEAR = "clear"
}
