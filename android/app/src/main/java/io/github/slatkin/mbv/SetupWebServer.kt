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
import java.util.concurrent.atomic.AtomicBoolean
import org.json.JSONObject

/**
 * Temporary LAN HTTP server for configuring Services and Feeds from a phone or
 * computer browser while the TV Settings screen is open.
 *
 * Uses only the JDK standard library and `org.json` — no third-party HTTP
 * dependencies. All mutations flow through [configHandler] (i.e.
 * [MbvBridge.configJson]), and successful writes notify [onSnapshotUpdated] so
 * the Compose TV screen stays in sync live.
 */
class SetupWebServer(
    private val configHandler: (String) -> String,
    private val onSnapshotUpdated: (String) -> Unit,
    private val preferredPort: Int = DEFAULT_PORT,
) {
    private val running = AtomicBoolean(false)

    @Volatile
    private var serverSocket: ServerSocket? = null

    @Volatile
    private var workerPool: ExecutorService? = null

    @Volatile
    private var boundPort: Int = -1

    /**
     * Binds [preferredPort] (falling back to an ephemeral port if it is in use),
     * starts the accept thread and worker pool, and returns the bound port.
     */
    @Synchronized
    fun start(): Int {
        if (running.get() && boundPort > 0) {
            return boundPort
        }
        val socket = try {
            ServerSocket(preferredPort)
        } catch (_: IOException) {
            ServerSocket(0)
        }
        val pool = Executors.newFixedThreadPool(WORKER_THREADS) { runnable ->
            Thread(runnable, "mbv-setup-web-worker").apply { isDaemon = true }
        }
        serverSocket = socket
        workerPool = pool
        boundPort = socket.localPort
        running.set(true)

        val acceptThread = Thread(
            { acceptLoop(socket, pool) },
            "mbv-setup-web-accept",
        )
        acceptThread.isDaemon = true
        acceptThread.start()

        return boundPort
    }

    /** Closes the listening socket and shuts down workers cleanly (idempotent). */
    @Synchronized
    fun stop() {
        running.set(false)
        boundPort = -1
        runCatching { serverSocket?.close() }
        serverSocket = null
        runCatching { workerPool?.shutdownNow() }
        workerPool = null
    }

    private fun acceptLoop(socket: ServerSocket, pool: ExecutorService) {
        while (running.get()) {
            val client = try {
                socket.accept()
            } catch (_: SocketException) {
                break
            } catch (_: IOException) {
                if (!running.get()) break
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
                if (lines.isEmpty()) return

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

                when {
                    method == "GET" && (path == "/" || path == "/index.html") -> {
                        writeResponse(output, 200, "OK", CONTENT_TYPE_HTML, INDEX_HTML)
                    }
                    method == "GET" && path == "/api/settings" -> {
                        handleGetSettings(output)
                    }
                    method == "POST" && path == "/api/settings" -> {
                        handlePostSettings(input, headers, output)
                    }
                    else -> {
                        writeResponse(output, 404, "Not Found", CONTENT_TYPE_TEXT, "Not found\n")
                    }
                }
            }
        }
    }

    private fun handleGetSettings(output: OutputStream) {
        val response = try {
            configHandler(SNAPSHOT_REQUEST)
        } catch (error: Exception) {
            writeJsonError(output, 500, "Internal Server Error", error.message ?: "snapshot failed")
            return
        }
        if (hasErrorField(response)) {
            writeResponse(output, 400, "Bad Request", CONTENT_TYPE_JSON, response)
        } else {
            writeResponse(output, 200, "OK", CONTENT_TYPE_JSON, response)
        }
    }

    private fun handlePostSettings(
        input: BufferedInputStream,
        headers: Map<String, String>,
        output: OutputStream,
    ) {
        val lengthHeader = headers["content-length"]
        val contentLength = lengthHeader?.toIntOrNull()
        if (contentLength == null || contentLength < 0) {
            writeJsonError(output, 400, "Bad Request", "Missing or invalid Content-Length")
            return
        }
        if (contentLength > MAX_BODY_BYTES) {
            writeJsonError(output, 413, "Payload Too Large", "Request body exceeds 64 KiB limit")
            return
        }
        val bodyBytes = readExactBytes(input, contentLength)
        if (bodyBytes == null) {
            writeJsonError(output, 400, "Bad Request", "Unexpected end of request body")
            return
        }
        val body = String(bodyBytes, StandardCharsets.UTF_8)
        val response = try {
            configHandler(body)
        } catch (error: Exception) {
            writeJsonError(output, 500, "Internal Server Error", error.message ?: "request failed")
            return
        }
        if (hasErrorField(response)) {
            writeResponse(output, 400, "Bad Request", CONTENT_TYPE_JSON, response)
        } else {
            writeResponse(output, 200, "OK", CONTENT_TYPE_JSON, response)
            runCatching { onSnapshotUpdated(response) }
        }
    }

    private fun hasErrorField(json: String): Boolean =
        runCatching { JSONObject(json).optString("error").isNotEmpty() }.getOrDefault(false)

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
        private const val SNAPSHOT_REQUEST = "{\"op\":\"snapshot\"}"

        private const val CONTENT_TYPE_HTML = "text/html; charset=utf-8"
        private const val CONTENT_TYPE_JSON = "application/json; charset=utf-8"
        private const val CONTENT_TYPE_TEXT = "text/plain; charset=utf-8"

        private val INDEX_HTML = """
<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>mbv Android TV Setup</title>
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
  input, select {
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
  input:focus, select:focus {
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
  .feed-list {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .feed-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 12px;
    border-radius: 8px;
    background: #1E2326;
    border: 1px solid #475258;
  }
  .feed-info {
    flex: 1 1 220px;
    min-width: 0;
  }
  .feed-title {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
    font-weight: 600;
    color: #E9E1CC;
  }
  .feed-url {
    margin-top: 3px;
    font-size: 0.85rem;
    color: #9DA9A0;
    word-break: break-all;
  }
  .divider {
    height: 1px;
    background: #475258;
    margin: 4px 0;
  }
</style>
</head>
<body>
<div class="container">
  <header>
    <h1>mbv Android TV Setup</h1>
    <p class="subtitle" id="header-meta">Loading settings from TV…</p>
  </header>

  <section class="card" id="card-emby">
    <div class="card-header">
      <h2>Emby</h2>
      <span class="badge badge-muted" id="emby-badge">Not configured</span>
    </div>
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

  <section class="card" id="card-audiobookshelf">
    <div class="card-header">
      <h2>Audiobookshelf</h2>
      <span class="badge badge-muted" id="audiobookshelf-badge">Not configured</span>
    </div>
    <p class="meta" id="audiobookshelf-meta"></p>
    <div class="status" id="audiobookshelf-status"></div>
    <form id="audiobookshelf-form">
      <label>
        Server URL
        <input type="url" id="audiobookshelf-url" placeholder="https://abs.example.com" autocomplete="url" required>
      </label>
      <label>
        API Key
        <input type="password" id="audiobookshelf-key" placeholder="API key" autocomplete="off" required>
      </label>
      <div class="actions">
        <button type="submit" class="btn-primary">Save</button>
        <button type="button" class="btn-danger" id="audiobookshelf-remove" style="display:none">Remove</button>
      </div>
    </form>
  </section>

  <section class="card" id="card-subsonic">
    <div class="card-header">
      <h2>Subsonic</h2>
      <span class="badge badge-muted" id="subsonic-badge">Not configured</span>
    </div>
    <p class="meta" id="subsonic-meta"></p>
    <div class="status" id="subsonic-status"></div>
    <form id="subsonic-form">
      <label>
        Server URL
        <input type="url" id="subsonic-url" placeholder="https://subsonic.example.com" autocomplete="url" required>
      </label>
      <label>
        Username
        <input type="text" id="subsonic-user" placeholder="username" autocomplete="username" required>
      </label>
      <label>
        Password
        <input type="password" id="subsonic-pass" placeholder="password" autocomplete="current-password" required>
      </label>
      <div class="actions">
        <button type="submit" class="btn-primary">Save</button>
        <button type="button" class="btn-danger" id="subsonic-remove" style="display:none">Remove</button>
      </div>
    </form>
  </section>

  <section class="card" id="card-feeds">
    <div class="card-header">
      <h2>Feeds</h2>
      <span class="badge badge-muted" id="feeds-badge">0 configured</span>
    </div>
    <div class="status" id="feeds-status"></div>
    <div class="feed-list" id="feeds-list"></div>
    <div class="divider"></div>
    <form id="feeds-form">
      <label>
        Name (optional)
        <input type="text" id="feed-name" placeholder="Podcast or channel name">
      </label>
      <label>
        Feed URL
        <input type="url" id="feed-url" placeholder="https://example.com/feed.xml" required>
      </label>
      <label>
        Kind
        <select id="feed-kind">
          <option value="video">video</option>
          <option value="audio">audio</option>
        </select>
      </label>
      <div class="actions">
        <button type="submit" class="btn-primary">Add Feed</button>
      </div>
    </form>
  </section>
</div>
<script>
(function() {
  const headerMeta = document.getElementById('header-meta');

  function setStatus(prefix, kind, text) {
    const el = document.getElementById(prefix + '-status');
    el.className = 'status' + (text ? ' show ' + kind : '');
    el.textContent = text || '';
  }

  function setCardDisabled(cardId, disabled) {
    const card = document.getElementById(cardId);
    card.querySelectorAll('button').forEach(btn => { btn.disabled = disabled; });
  }

  function applySnapshot(snap) {
    const listen = snap.daemonTcpListen || 'unavailable';
    headerMeta.textContent = 'mbvd TCP ctrl listen: ' + listen + ' • Connected';

    const byName = {};
    (snap.services || []).forEach(s => { byName[s.service] = s; });

    ['emby', 'audiobookshelf', 'subsonic'].forEach(name => {
      const s = byName[name] || { configured: false, serverUrl: '', account: '' };
      const badge = document.getElementById(name + '-badge');
      const meta = document.getElementById(name + '-meta');
      const removeBtn = document.getElementById(name + '-remove');
      const urlInput = document.getElementById(name + '-url');
      const userInput = document.getElementById(name + '-user');

      if (s.configured) {
        badge.textContent = 'Configured';
        badge.className = 'badge badge-ok';
        meta.textContent = s.account ? (s.serverUrl + ' (' + s.account + ')') : s.serverUrl;
        removeBtn.style.display = '';
      } else {
        badge.textContent = 'Not configured';
        badge.className = 'badge badge-muted';
        meta.textContent = '';
        removeBtn.style.display = 'none';
      }
      if (urlInput && !urlInput.value && s.serverUrl) {
        urlInput.value = s.serverUrl;
      }
      if (userInput && !userInput.value && s.account) {
        userInput.value = s.account;
      }
    });

    const feeds = snap.feeds || [];
    const feedsBadge = document.getElementById('feeds-badge');
    feedsBadge.textContent = feeds.length + ' configured';
    feedsBadge.className = feeds.length > 0 ? 'badge badge-ok' : 'badge badge-muted';

    const list = document.getElementById('feeds-list');
    list.innerHTML = '';
    if (feeds.length === 0) {
      const empty = document.createElement('p');
      empty.className = 'meta';
      empty.textContent = 'No feeds configured yet.';
      list.appendChild(empty);
    } else {
      feeds.forEach(feed => {
        const row = document.createElement('div');
        row.className = 'feed-row';

        const info = document.createElement('div');
        info.className = 'feed-info';

        const title = document.createElement('div');
        title.className = 'feed-title';

        const nameSpan = document.createElement('span');
        nameSpan.textContent = feed.name || feed.url;
        title.appendChild(nameSpan);

        const kindBadge = document.createElement('span');
        kindBadge.className = 'badge badge-muted';
        kindBadge.textContent = feed.kind || 'video';
        title.appendChild(kindBadge);

        const urlDiv = document.createElement('div');
        urlDiv.className = 'feed-url';
        urlDiv.textContent = feed.url;

        info.appendChild(title);
        info.appendChild(urlDiv);

        const btn = document.createElement('button');
        btn.type = 'button';
        btn.className = 'btn-danger';
        btn.textContent = 'Remove';
        btn.addEventListener('click', () => {
          postMutation('feeds', { op: 'remove', service: 'feeds', url: feed.url }, 'Removed.');
        });

        row.appendChild(info);
        row.appendChild(btn);
        list.appendChild(row);
      });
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

  async function postMutation(prefix, payload, successMessage, onSuccess) {
    setStatus(prefix, 'info', 'Saving…');
    setCardDisabled('card-' + prefix, true);
    try {
      const res = await fetch('/api/settings', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(payload),
      });
      const data = await res.json();
      if (!res.ok || data.error) {
        setStatus(prefix, 'err', data.error || ('Request failed (' + res.status + ')'));
        return;
      }
      applySnapshot(data);
      if (onSuccess) onSuccess();
      setStatus(prefix, 'ok', successMessage);
    } catch (err) {
      setStatus(prefix, 'err', 'Network error: ' + err.message);
    } finally {
      setCardDisabled('card-' + prefix, false);
    }
  }

  document.getElementById('emby-form').addEventListener('submit', e => {
    e.preventDefault();
    postMutation('emby', {
      op: 'save',
      service: 'emby',
      serverUrl: document.getElementById('emby-url').value.trim(),
      username: document.getElementById('emby-user').value.trim(),
      password: document.getElementById('emby-pass').value,
    }, 'Saved!', () => { document.getElementById('emby-pass').value = ''; });
  });
  document.getElementById('emby-remove').addEventListener('click', () => {
    postMutation('emby', { op: 'remove', service: 'emby' }, 'Removed.', () => {
      document.getElementById('emby-url').value = '';
      document.getElementById('emby-user').value = '';
      document.getElementById('emby-pass').value = '';
    });
  });

  document.getElementById('audiobookshelf-form').addEventListener('submit', e => {
    e.preventDefault();
    postMutation('audiobookshelf', {
      op: 'save',
      service: 'audiobookshelf',
      serverUrl: document.getElementById('audiobookshelf-url').value.trim(),
      apiKey: document.getElementById('audiobookshelf-key').value,
    }, 'Saved!', () => { document.getElementById('audiobookshelf-key').value = ''; });
  });
  document.getElementById('audiobookshelf-remove').addEventListener('click', () => {
    postMutation('audiobookshelf', { op: 'remove', service: 'audiobookshelf' }, 'Removed.', () => {
      document.getElementById('audiobookshelf-url').value = '';
      document.getElementById('audiobookshelf-key').value = '';
    });
  });

  document.getElementById('subsonic-form').addEventListener('submit', e => {
    e.preventDefault();
    postMutation('subsonic', {
      op: 'save',
      service: 'subsonic',
      serverUrl: document.getElementById('subsonic-url').value.trim(),
      username: document.getElementById('subsonic-user').value.trim(),
      password: document.getElementById('subsonic-pass').value,
    }, 'Saved!', () => { document.getElementById('subsonic-pass').value = ''; });
  });
  document.getElementById('subsonic-remove').addEventListener('click', () => {
    postMutation('subsonic', { op: 'remove', service: 'subsonic' }, 'Removed.', () => {
      document.getElementById('subsonic-url').value = '';
      document.getElementById('subsonic-user').value = '';
      document.getElementById('subsonic-pass').value = '';
    });
  });

  document.getElementById('feeds-form').addEventListener('submit', e => {
    e.preventDefault();
    postMutation('feeds', {
      op: 'save',
      service: 'feeds',
      name: document.getElementById('feed-name').value.trim(),
      url: document.getElementById('feed-url').value.trim(),
      kind: document.getElementById('feed-kind').value,
    }, 'Saved!', () => {
      document.getElementById('feed-name').value = '';
      document.getElementById('feed-url').value = '';
    });
  });

  loadSnapshot();
})();
</script>
</body>
</html>
""".trimIndent()
    }
}
