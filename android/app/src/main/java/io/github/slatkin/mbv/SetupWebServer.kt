package io.github.slatkin.mbv

import java.io.BufferedInputStream
import java.io.ByteArrayOutputStream
import java.io.IOException
import java.io.OutputStream
import java.net.ServerSocket
import java.net.Socket
import java.net.SocketException
import java.nio.charset.StandardCharsets
import java.util.Locale
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors
import org.json.JSONObject

/**
 * A client error that a request handler reports to [SetupWebServer]. The server
 * answers it with a 400 JSON error that carries [message].
 */
class SetupWebBadRequest(message: String) : Exception(message)

/**
 * Temporary LAN HTTP server for configuring Emby and the snapclient on `mbvd`
 * from a phone or computer browser while the TV Settings screen is open.
 *
 * Uses only the JDK standard library and `org.json` — no third-party HTTP
 * dependencies. All Emby mutations flow through [configHandler] (i.e.
 * [MbvBridge.configJson]), all snapclient mutations flow through
 * [snapclientHandler], and successful Emby writes notify [onSnapshotUpdated] so
 * the Compose TV screen stays in sync live.
 */
class SetupWebServer(
    private val configHandler: (String) -> String,
    private val snapclientHandler: (String?) -> String,
    private val onSnapshotUpdated: (String) -> Unit,
) {
    @Volatile
    private var serverSocket: ServerSocket? = null

    @Volatile
    private var workerPool: ExecutorService? = null

    @Volatile
    private var boundPort: Int = 0

    /**
     * Binds [DEFAULT_PORT] (falling back to an ephemeral port if it is in use),
     * starts the accept thread and worker pool, and returns the bound port.
     * Call once per instance.
     */
    fun start(): Int {
        val socket = try {
            ServerSocket(DEFAULT_PORT)
        } catch (_: IOException) {
            ServerSocket(0)
        }
        val pool = Executors.newFixedThreadPool(WORKER_THREADS) { runnable ->
            Thread(runnable, "mbv-setup-web-worker").apply { isDaemon = true }
        }
        serverSocket = socket
        workerPool = pool
        boundPort = socket.localPort

        val acceptThread = Thread(
            { acceptLoop(socket, pool) },
            "mbv-setup-web-accept",
        )
        acceptThread.isDaemon = true
        acceptThread.start()

        return socket.localPort
    }

    /** Closes the listening socket and shuts down workers cleanly (idempotent). */
    fun stop() {
        runCatching { serverSocket?.close() }
        serverSocket = null
        runCatching { workerPool?.shutdownNow() }
        workerPool = null
    }

    private fun acceptLoop(socket: ServerSocket, pool: ExecutorService) {
        while (!socket.isClosed) {
            val client = try {
                socket.accept()
            } catch (_: SocketException) {
                break
            } catch (_: IOException) {
                continue
            }
            try {
                pool.execute { handleClient(client) }
            } catch (_: Exception) {
                runCatching { client.close() }
            }
        }
    }

    private fun handleClient(client: Socket) {
        client.use { socket ->
            runCatching {
                socket.soTimeout = CLIENT_TIMEOUT_MS
                val input = BufferedInputStream(socket.getInputStream())
                val output = socket.getOutputStream()
                val headerBlock = readHeaders(input) ?: return
                val lines = headerBlock.split("\r\n")

                val requestParts = lines[0].split(' ')
                if (requestParts.size < 2) {
                    writeResponse(
                        output,
                        400,
                        "Bad Request",
                        CONTENT_TYPE_TEXT,
                        "Malformed request line\n",
                    )
                    return
                }
                val method = requestParts[0].uppercase(Locale.US)
                val path = requestParts[1].substringBefore('?')

                val headers = HashMap<String, String>()
                for (i in 1 until lines.size) {
                    val line = lines[i]
                    val colon = line.indexOf(':')
                    if (colon > 0) {
                        val key = line.substring(0, colon).trim().lowercase(Locale.US)
                        val value = line.substring(colon + 1).trim()
                        headers[key] = value
                    }
                }

                if (!validHostAndOrigin(headers)) {
                    writeJsonError(output, 403, "Forbidden", "Request host or origin is not allowed")
                    return
                }

                when {
                    method == "GET" && (path == "/" || path == "/index.html") -> {
                        writeResponse(output, 200, "OK", CONTENT_TYPE_HTML, INDEX_HTML)
                    }
                    method == "GET" && path == "/api/settings" -> {
                        respondFromConfig(output, SNAPSHOT_REQUEST)
                    }
                    method == "POST" && path == "/api/settings" -> {
                        handlePostSettings(input, headers, output)
                    }
                    method == "GET" && path == "/api/snapclient" -> {
                        respondFromSnapclient(output, null)
                    }
                    method == "POST" && path == "/api/snapclient" -> {
                        handlePostSnapclient(input, headers, output)
                    }
                    else -> {
                        writeResponse(output, 404, "Not Found", CONTENT_TYPE_TEXT, "Not found\n")
                    }
                }
            }
        }
    }

    private fun validHostAndOrigin(headers: Map<String, String>): Boolean {
        val host = headers["host"]
        if (!validHost(host)) return false
        val origin = headers["origin"]
        if (origin != null && !origin.equals("http://$host", ignoreCase = true)) return false
        return true
    }

    private fun validHost(host: String?): Boolean {
        if (host.isNullOrBlank()) return false
        val hostName: String
        val portText: String
        if (host.startsWith("[")) {
            val close = host.indexOf(']')
            if (close <= 1 || close + 2 > host.length || host[close + 1] != ':') return false
            hostName = host.substring(1, close)
            portText = host.substring(close + 2)
            if (!hostName.matches(Regex("[0-9a-fA-F:.%]+"))) return false
        } else {
            val colon = host.lastIndexOf(':')
            if (colon <= 0 || colon == host.length - 1) return false
            hostName = host.substring(0, colon)
            portText = host.substring(colon + 1)
            if (!hostName.equals("localhost", ignoreCase = true) && !isIpv4(hostName)) return false
        }
        if (portText.toIntOrNull() != boundPort) return false
        return true
    }

    private fun isIpv4(host: String): Boolean {
        val parts = host.split('.')
        if (parts.size != 4) return false
        return parts.all { part ->
            part.isNotEmpty() && part.all(Char::isDigit) && part.toIntOrNull()?.let { it in 0..255 } == true
        }
    }

    private fun handlePostSettings(
        input: BufferedInputStream,
        headers: Map<String, String>,
        output: OutputStream,
    ) {
        val body = readJsonBody(input, headers, output) ?: return
        val saved = respondFromConfig(output, body)
        if (saved != null) runCatching { onSnapshotUpdated(saved) }
    }

    private fun handlePostSnapclient(
        input: BufferedInputStream,
        headers: Map<String, String>,
        output: OutputStream,
    ) {
        val body = readJsonBody(input, headers, output) ?: return
        respondFromSnapclient(output, body)
    }

    /**
     * Checks the Origin and `application/json` headers of a POST, then reads its
     * body. Returns null after writing the error response.
     */
    private fun readJsonBody(
        input: BufferedInputStream,
        headers: Map<String, String>,
        output: OutputStream,
    ): String? {
        val origin = headers["origin"]
        if (origin == null || !origin.equals("http://${headers["host"]}", ignoreCase = true)) {
            writeJsonError(output, 403, "Forbidden", "Missing or invalid Origin")
            return null
        }
        val contentType = headers["content-type"]?.substringBefore(';')?.trim()?.lowercase(Locale.US)
        if (contentType != "application/json") {
            writeJsonError(output, 415, "Unsupported Media Type", "Content-Type must be application/json")
            return null
        }
        val lengthHeader = headers["content-length"]
        val contentLength = lengthHeader?.toIntOrNull()
        if (contentLength == null || contentLength < 0) {
            writeJsonError(output, 400, "Bad Request", "Missing or invalid Content-Length")
            return null
        }
        if (contentLength > MAX_BODY_BYTES) {
            writeJsonError(output, 413, "Payload Too Large", "Request body exceeds 64 KiB limit")
            return null
        }
        val bodyBytes = readExactBytes(input, contentLength)
        if (bodyBytes == null) {
            writeJsonError(output, 400, "Bad Request", "Unexpected end of request body")
            return null
        }
        return String(bodyBytes, StandardCharsets.UTF_8)
    }

    /** Answers with [configHandler]'s reply; returns it only on success. */
    private fun respondFromConfig(output: OutputStream, request: String): String? {
        val response = try {
            configHandler(request)
        } catch (error: Exception) {
            writeJsonError(output, 500, "Internal Server Error", error.message ?: "request failed")
            return null
        }
        if (hasErrorField(response)) {
            writeResponse(output, 400, "Bad Request", CONTENT_TYPE_JSON, response)
            return null
        }
        writeResponse(output, 200, "OK", CONTENT_TYPE_JSON, response)
        return response
    }

    private fun hasErrorField(json: String): Boolean =
        runCatching { JSONObject(json).optString("error").isNotEmpty() }.getOrDefault(false)

    /**
     * Answers with [snapclientHandler]'s reply. A [SetupWebBadRequest] from the
     * handler becomes a 400 JSON error, any other failure a 500.
     */
    private fun respondFromSnapclient(output: OutputStream, request: String?) {
        val response = try {
            snapclientHandler(request)
        } catch (error: SetupWebBadRequest) {
            writeJsonError(output, 400, "Bad Request", error.message ?: "Bad Request")
            return
        } catch (error: Exception) {
            writeJsonError(output, 500, "Internal Server Error", error.message ?: "request failed")
            return
        }
        writeResponse(output, 200, "OK", CONTENT_TYPE_JSON, response)
    }

    private fun writeJsonError(output: OutputStream, status: Int, reason: String, message: String) {
        val body = JSONObject().put("error", message).toString()
        writeResponse(output, status, reason, CONTENT_TYPE_JSON, body)
    }

    private fun writeResponse(
        output: OutputStream,
        status: Int,
        reason: String,
        contentType: String,
        body: String,
    ) {
        val bodyBytes = body.toByteArray(StandardCharsets.UTF_8)
        val header = buildString {
            append("HTTP/1.1 ").append(status).append(' ').append(reason).append("\r\n")
            append("Content-Type: ").append(contentType).append("\r\n")
            append("Content-Length: ").append(bodyBytes.size).append("\r\n")
            append("Connection: close\r\n")
            append("Cache-Control: no-store\r\n")
            append("\r\n")
        }
        output.write(header.toByteArray(StandardCharsets.US_ASCII))
        output.write(bodyBytes)
        output.flush()
    }

    /** Reads HTTP request line and headers up to `\r\n\r\n`, capped at [MAX_HEADER_BYTES]. */
    private fun readHeaders(input: BufferedInputStream): String? {
        val buffer = ByteArrayOutputStream()
        var matched = 0
        while (buffer.size() < MAX_HEADER_BYTES) {
            val byte = input.read()
            if (byte == -1) return null
            buffer.write(byte)
            matched = when {
                matched == 0 && byte == '\r'.code -> 1
                matched == 1 && byte == '\n'.code -> 2
                matched == 2 && byte == '\r'.code -> 3
                matched == 3 && byte == '\n'.code -> 4
                byte == '\r'.code -> 1
                else -> 0
            }
            if (matched == 4) {
                val bytes = buffer.toByteArray()
                return String(bytes, 0, bytes.size - 4, StandardCharsets.ISO_8859_1)
            }
        }
        return null
    }

    private fun readExactBytes(input: BufferedInputStream, length: Int): ByteArray? {
        val result = ByteArray(length)
        var offset = 0
        while (offset < length) {
            val count = input.read(result, offset, length - offset)
            if (count == -1) return null
            offset += count
        }
        return result
    }

    companion object {
        const val DEFAULT_PORT = 8765

        private const val WORKER_THREADS = 4
        private const val CLIENT_TIMEOUT_MS = 10_000
        private const val MAX_HEADER_BYTES = 16 * 1024
        private const val MAX_BODY_BYTES = 64 * 1024

        private const val CONTENT_TYPE_HTML = "text/html; charset=utf-8"
        private const val CONTENT_TYPE_JSON = "application/json; charset=utf-8"
        private const val CONTENT_TYPE_TEXT = "text/plain; charset=utf-8"

        private val INDEX_HTML = """
<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>mbvd Setup</title>
<style>
  *, *::before, *::after { box-sizing: border-box; }
  body {
    margin: 0;
    padding: 20px 16px 48px;
    background: #1E2326;
    color: #D3C6AA;
    font-family: system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
    line-height: 1.5;
  }
  .container {
    max-width: 720px;
    margin: 0 auto;
    display: flex;
    flex-direction: column;
    gap: 18px;
  }
  header {
    padding-bottom: 6px;
    border-bottom: 1px solid #475258;
  }
  h1 {
    margin: 0 0 6px;
    font-size: 1.65rem;
    color: #E9E1CC;
  }
  h2 {
    margin: 0;
    font-size: 1.15rem;
    color: #E9E1CC;
  }
  .subtitle {
    margin: 0;
    color: #9DA9A0;
    font-size: 0.92rem;
  }
  .card {
    background: #272E33;
    border: 1px solid #475258;
    border-radius: 10px;
    padding: 18px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .card-header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  .badge {
    display: inline-block;
    padding: 3px 10px;
    border-radius: 999px;
    font-size: 0.8rem;
    font-weight: 600;
  }
  .badge-ok {
    background: #3C4841;
    color: #A7C080;
  }
  .badge-muted {
    background: #343F44;
    color: #9DA9A0;
  }
  .meta {
    margin: 0;
    color: #9DA9A0;
    font-size: 0.88rem;
    word-break: break-all;
  }
  .note {
    margin: 0;
    color: #9DA9A0;
    font-size: 0.9rem;
  }
  form {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 5px;
    font-size: 0.88rem;
    color: #D3C6AA;
  }
  input {
    width: 100%;
    min-height: 44px;
    padding: 10px 12px;
    border-radius: 6px;
    border: 1px solid #475258;
    background: #343F44;
    color: #D3C6AA;
    font-size: 1rem;
    outline: none;
  }
  input::placeholder {
    color: #9DA9A0;
  }
  input:focus {
    border-color: #A7C080;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: 2px;
  }
  button {
    min-height: 44px;
    padding: 10px 18px;
    border-radius: 6px;
    font-size: 0.95rem;
    cursor: pointer;
    border: none;
  }
  button:disabled {
    opacity: 0.6;
    cursor: wait;
  }
  .btn-primary {
    background: #A7C080;
    color: #1E2326;
    font-weight: 700;
  }
  .btn-danger {
    background: #4C3743;
    color: #E67E80;
    border: 1px solid #E67E80;
    font-weight: 600;
  }
  .status {
    display: none;
    padding: 10px 12px;
    border-radius: 6px;
    font-size: 0.9rem;
    word-break: break-word;
  }
  .status.show { display: block; }
  .status.ok {
    background: #3C4841;
    color: #A7C080;
  }
  .status.err {
    background: #4C3743;
    color: #E67E80;
  }
  .status.info {
    background: #343F44;
    color: #D3C6AA;
  }
</style>
</head>
<body>
<div class="container">
  <header>
    <h1>mbvd Setup</h1>
    <p class="subtitle" id="header-meta">Loading settings from TV…</p>
  </header>

  <section class="card" id="card-emby">
    <div class="card-header">
      <h2>Emby</h2>
      <span class="badge badge-muted" id="emby-badge">Not configured</span>
    </div>
    <p class="note">Only Emby requires a login here so desktop mbv can discover this receiver. Audiobookshelf, Subsonic, and Feeds credentials ride along automatically when you queue from desktop mbv.</p>
    <p class="meta" id="emby-meta"></p>
    <div class="status" id="emby-status"></div>
    <form id="emby-form">
      <label>
        Server URL
        <input type="url" id="emby-url" placeholder="https://emby.example.com" autocomplete="url" required>
      </label>
      <label>
        Username
        <input type="text" id="emby-user" placeholder="username" autocomplete="username" required>
      </label>
      <label>
        Password
        <input type="password" id="emby-pass" placeholder="password" autocomplete="current-password">
      </label>
      <div class="actions">
        <button type="submit" class="btn-primary">Save</button>
        <button type="button" class="btn-danger" id="emby-remove" style="display:none">Remove</button>
      </div>
    </form>
  </section>

  <section class="card" id="card-snapcast">
    <div class="card-header">
      <h2>Snapcast</h2>
      <span class="badge badge-muted" id="snap-badge">No server</span>
    </div>
    <p class="meta" id="snap-server"></p>
    <div class="status" id="snap-status"></div>
    <form id="snap-form">
      <label>
        Server host
        <input type="text" id="snap-host" placeholder="192.168.1.20">
      </label>
      <label>
        Server port
        <input type="number" id="snap-port" min="1" max="65535" placeholder="1704">
      </label>
      <div class="actions">
        <button type="submit" class="btn-primary">Save</button>
        <button type="button" class="btn-danger" id="snap-clear">Clear</button>
      </div>
    </form>
  </section>
</div>
<script>
(function() {
  const headerMeta = document.getElementById('header-meta');

  function setStatus(kind, text) {
    const el = document.getElementById('emby-status');
    el.className = 'status' + (text ? ' show ' + kind : '');
    el.textContent = text || '';
  }

  function setDisabled(disabled) {
    const card = document.getElementById('card-emby');
    card.querySelectorAll('button').forEach(btn => { btn.disabled = disabled; });
  }

  function applySnapshot(snap) {
    const listen = snap.daemonTcpListen || 'unavailable';
    headerMeta.textContent = 'mbvd TCP ctrl listen: ' + listen + ' • Connected';

    const emby = snap.emby || { configured: false, serverUrl: '', account: '' };
    const badge = document.getElementById('emby-badge');
    const meta = document.getElementById('emby-meta');
    const removeBtn = document.getElementById('emby-remove');
    const urlInput = document.getElementById('emby-url');
    const userInput = document.getElementById('emby-user');

    if (emby.configured) {
      badge.textContent = 'Configured';
      badge.className = 'badge badge-ok';
      meta.textContent = emby.account ? (emby.serverUrl + ' (' + emby.account + ')') : emby.serverUrl;
      removeBtn.style.display = '';
    } else {
      badge.textContent = 'Not configured';
      badge.className = 'badge badge-muted';
      meta.textContent = '';
      removeBtn.style.display = 'none';
    }
    if (urlInput && !urlInput.value && emby.serverUrl) {
      urlInput.value = emby.serverUrl;
    }
    if (userInput && !userInput.value && emby.account) {
      userInput.value = emby.account;
    }
  }

  async function loadSnapshot() {
    try {
      const res = await fetch('/api/settings', { cache: 'no-store' });
      const data = await res.json();
      if (!res.ok || data.error) {
        headerMeta.textContent = 'Error loading settings: ' + (data.error || res.statusText);
        return;
      }
      applySnapshot(data);
    } catch (err) {
      headerMeta.textContent = 'Could not reach TV setup server: ' + err.message;
    }
  }

  async function postMutation(payload, successMessage, onSuccess) {
    setStatus('info', 'Saving…');
    setDisabled(true);
    try {
      const res = await fetch('/api/settings', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(payload),
      });
      const data = await res.json();
      if (!res.ok || data.error) {
        setStatus('err', data.error || ('Request failed (' + res.status + ')'));
        return;
      }
      applySnapshot(data);
      if (onSuccess) onSuccess();
      setStatus('ok', successMessage);
    } catch (err) {
      setStatus('err', 'Network error: ' + err.message);
    } finally {
      setDisabled(false);
    }
  }

  document.getElementById('emby-form').addEventListener('submit', e => {
    e.preventDefault();
    postMutation({
      op: 'save',
      serverUrl: document.getElementById('emby-url').value.trim(),
      username: document.getElementById('emby-user').value.trim(),
      password: document.getElementById('emby-pass').value,
    }, 'Saved!', () => { document.getElementById('emby-pass').value = ''; });
  });

  document.getElementById('emby-remove').addEventListener('click', () => {
    postMutation({ op: 'remove' }, 'Removed.', () => {
      document.getElementById('emby-url').value = '';
      document.getElementById('emby-user').value = '';
      document.getElementById('emby-pass').value = '';
    });
  });

  const snapBadge = document.getElementById('snap-badge');
  const snapServer = document.getElementById('snap-server');
  const snapHost = document.getElementById('snap-host');
  const snapPort = document.getElementById('snap-port');
  const SNAP_WORDS = { connected: 'Connected', connecting: 'Connecting', noServer: 'No server' };
  let snapHostEdited = false;
  let snapPortEdited = false;

  function setSnapStatus(kind, text) {
    const el = document.getElementById('snap-status');
    el.className = 'status' + (text ? ' show ' + kind : '');
    el.textContent = text || '';
  }

  function setSnapDisabled(disabled) {
    const card = document.getElementById('card-snapcast');
    card.querySelectorAll('button').forEach(btn => { btn.disabled = disabled; });
  }

  function applySnapState(state) {
    snapBadge.textContent = SNAP_WORDS[state.status] || 'No server';
    snapBadge.className = 'badge ' + (state.status === 'connected' ? 'badge-ok' : 'badge-muted');
    snapServer.textContent = state.server ? ('Server in use: ' + state.server) : '';
    if (!snapHostEdited && document.activeElement !== snapHost) {
      snapHost.value = state.host || '';
    }
    if (!snapPortEdited && document.activeElement !== snapPort) {
      snapPort.value = state.port ? String(state.port) : '';
    }
  }

  async function loadSnapState() {
    try {
      const res = await fetch('/api/snapclient', { cache: 'no-store' });
      const data = await res.json();
      if (!res.ok || data.error) {
        setSnapStatus('err', data.error || ('Request failed (' + res.status + ')'));
        return;
      }
      applySnapState(data);
    } catch (err) {
      setSnapStatus('err', 'Could not reach TV setup server: ' + err.message);
    }
  }

  async function postSnap(payload, successMessage) {
    setSnapStatus('info', 'Saving…');
    setSnapDisabled(true);
    try {
      const res = await fetch('/api/snapclient', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(payload),
      });
      const data = await res.json();
      if (!res.ok || data.error) {
        setSnapStatus('err', data.error || ('Request failed (' + res.status + ')'));
        return;
      }
      snapHostEdited = false;
      snapPortEdited = false;
      applySnapState(data);
      setSnapStatus('ok', successMessage);
    } catch (err) {
      setSnapStatus('err', 'Network error: ' + err.message);
    } finally {
      setSnapDisabled(false);
    }
  }

  snapHost.addEventListener('input', () => { snapHostEdited = true; });
  snapPort.addEventListener('input', () => { snapPortEdited = true; });

  document.getElementById('snap-form').addEventListener('submit', e => {
    e.preventDefault();
    postSnap({
      op: 'save',
      host: snapHost.value.trim(),
      port: snapPort.value.trim(),
    }, 'Saved.');
  });

  document.getElementById('snap-clear').addEventListener('click', () => {
    postSnap({ op: 'clear' }, 'Cleared.');
  });

  loadSnapshot();
  loadSnapState();
  setInterval(loadSnapState, 2000);
})();
</script>
</body>
</html>
""".trimIndent()
    }
}
