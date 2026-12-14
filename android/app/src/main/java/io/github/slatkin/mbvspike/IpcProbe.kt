package io.github.slatkin.mbvspike

import android.net.LocalSocket
import android.net.LocalSocketAddress
import java.io.IOException
import org.json.JSONArray
import org.json.JSONObject

/**
 * Minimal mpv IPC client for the spike (design D6.2): one command per call over a
 * [LocalSocket] connected to the filesystem path in `input-ipc-server`.
 *
 * mpv writes JSON replies and, interleaved with them, asynchronous event lines. This
 * client skips the events and returns the reply, which is the object that carries the
 * `error` field. There is no dependency beyond the platform.
 */
class IpcProbe(private val socketPath: String) {

    /**
     * Sends `get_property <name>` and returns the reply, which carries `error`.
     *
     * Throws [IOException] when the socket is missing, the read hits [TIMEOUT_MS], or
     * mpv closes the socket before replying.
     */
    fun getProperty(name: String): JSONObject {
        val socket = LocalSocket()
        try {
            socket.connect(LocalSocketAddress(socketPath, LocalSocketAddress.Namespace.FILESYSTEM))
            socket.soTimeout = TIMEOUT_MS
            val command = JSONObject().put("command", JSONArray().put("get_property").put(name))
            socket.outputStream.bufferedWriter().apply {
                write(command.toString())
                newLine()
                flush()
            }
            val reader = socket.inputStream.bufferedReader()
            while (true) {
                val line = reader.readLine()
                    ?: throw IOException("mpv closed the socket before replying to $name")
                val reply = JSONObject(line)
                if (reply.has("error")) {
                    return reply
                }
            }
        } finally {
            socket.close()
        }
    }

    private companion object {
        const val TIMEOUT_MS = 3_000
    }
}
