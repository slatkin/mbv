package io.github.slatkin.mbv

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.unit.dp
import androidx.tv.material3.Button
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.Text
import java.net.Inet4Address
import java.net.NetworkInterface
import java.util.Collections
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject

/** One Service row of the snapshot (`crates/mbv-android` `ServiceStatus`). */
private data class ServiceUi(
    val service: String,
    val configured: Boolean,
    val serverUrl: String,
    val account: String,
)

/** One Feed subscription row of the snapshot (`FeedSummary`). */
private data class FeedUi(val name: String, val url: String, val kind: String)

/** The Services and Feeds sections of a `SettingsSnapshot`, without the listen readout. */
private data class SettingsSnapshotUi(val services: List<ServiceUi>, val feeds: List<FeedUi>)

private const val SNAPSHOT_REQUEST = "{\"op\":\"snapshot\"}"

/**
 * The Settings destination (design D7): Service subscription management for
 * Emby, Audiobookshelf, Subsonic, and Feeds through [MbvBridge.configJson]
 * (each edit persists via `mbv-config`), plus the LAN address readout a
 * desktop Client needs to attach to `mbvd`'s TCP `ctrl` port.
 */
@Composable
fun SettingsScreen(ctrlClient: CtrlClient, modifier: Modifier = Modifier) {
    var snapshot by remember { mutableStateOf<SettingsSnapshotUi?>(null) }
    var listen by remember { mutableStateOf("") }
    var errorMessage by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()

    var webServerEnabled by remember { mutableStateOf(true) }
    var webPort by remember { mutableStateOf<Int?>(null) }
    var webServerError by remember { mutableStateOf<String?>(null) }

    DisposableEffect(webServerEnabled) {
        if (!webServerEnabled) {
            webPort = null
            webServerError = null
            return@DisposableEffect onDispose {}
        }
        val server = SetupWebServer(
            configHandler = { request -> MbvBridge.configJson(request) },
            onSnapshotUpdated = { responseJson ->
                scope.launch {
                    runCatching { parseSnapshot(JSONObject(responseJson)) }
                        .onSuccess { updated ->
                            snapshot = updated
                            errorMessage = null
                        }
                }
            },
        )
        runCatching { server.start() }
            .onSuccess { boundPort ->
                webPort = boundPort
                webServerError = null
            }
            .onFailure { failure ->
                webPort = null
                webServerError = failure.message ?: "could not start web setup server"
            }
        onDispose {
            server.stop()
            webPort = null
        }
    }

    // The Service edit form: which Service it belongs to and its field values.
    var editingService by remember { mutableStateOf<String?>(null) }
    var serverUrlField by remember { mutableStateOf("") }
    var accountField by remember { mutableStateOf("") }
    var secretField by remember { mutableStateOf("") }

    // The Feed edit form: open for a new row, or pre-filled for `editingFeedUrl`.
    var feedFormOpen by remember { mutableStateOf(false) }
    var editingFeedUrl by remember { mutableStateOf("") }
    var feedNameField by remember { mutableStateOf("") }
    var feedUrlField by remember { mutableStateOf("") }
    var feedKind by remember { mutableStateOf("video") }

    fun send(requestJson: String, closeForms: Boolean) {
        if (busy) return
        busy = true
        scope.launch {
            configRequest(requestJson)
                .onSuccess { response ->
                    // Every config answer is the snapshot left behind, so one
                    // assignment keeps Services, Feeds, and the readout in step.
                    snapshot = parseSnapshot(response)
                    errorMessage = null
                    if (closeForms) {
                        editingService = null
                        feedFormOpen = false
                        editingFeedUrl = ""
                        secretField = ""
                    }
                }
                .onFailure { failure ->
                    errorMessage = failure.message ?: "the settings request failed"
                }
            busy = false
        }
    }

    LaunchedEffect(Unit) {
        listen = runCatching {
            withContext(Dispatchers.IO) { MbvBridge.daemonStatusJson() }
        }.map { statusJson -> JSONObject(statusJson).optString("listen") }.getOrDefault("")
        configRequest(SNAPSHOT_REQUEST).fold(
            onSuccess = { response -> snapshot = parseSnapshot(response) },
            onFailure = { failure -> errorMessage = failure.message ?: "the settings snapshot failed" },
        )
    }

    val lanIp = remember { lanIpv4() }
    val port = listen.substringAfterLast(':')

    Column(
        modifier = modifier
            .fillMaxSize()
            .background(MaterialTheme.colorScheme.background)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 32.dp, vertical = 24.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Text("Settings", style = MaterialTheme.typography.headlineMedium)

        val webCardShape = RoundedCornerShape(8.dp)
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .background(MaterialTheme.colorScheme.surface, webCardShape)
                .border(1.dp, MaterialTheme.colorScheme.border, webCardShape)
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Text(
                "Web setup (phone or computer)",
                style = MaterialTheme.typography.titleMedium,
                color = MaterialTheme.colorScheme.onSurface,
            )
            if (webServerEnabled) {
                val activePort = webPort
                when {
                    activePort != null && lanIp != null -> {
                        Text(
                            "http://$lanIp:$activePort",
                            style = MaterialTheme.typography.headlineSmall,
                            fontWeight = FontWeight.Bold,
                            color = MaterialTheme.colorScheme.primary,
                        )
                    }
                    activePort != null -> {
                        Text(
                            "LAN IP unavailable (listening on port $activePort)",
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                    webServerError != null -> {
                        Text(
                            "Error: $webServerError",
                            color = MaterialTheme.colorScheme.error,
                        )
                    }
                }
                Text(
                    "Open this address on the same network to configure services without typing on the remote. Stops automatically when you leave Settings.",
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                Button(onClick = { webServerEnabled = false }) {
                    Text("Stop web setup")
                }
            } else {
                Text(
                    "Web setup is stopped.",
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                Button(onClick = { webServerEnabled = true }) {
                    Text("Start web setup")
                }
            }
        }

        Column {
            Text(
                "Connect a desktop mbv Client to this TV",
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Text(
                when {
                    lanIp != null && port.isNotEmpty() -> "$lanIp:$port"
                    port.isNotEmpty() -> "mbvd ctrl listen: $listen"
                    else -> "mbvd ctrl address unavailable"
                },
            )
        }
        if (busy) {
            Text("Working…", color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        errorMessage?.let { message ->
            Text("Error: $message", color = MaterialTheme.colorScheme.error)
        }

        snapshot?.services?.forEach { row ->
            Column(
                Modifier.fillMaxWidth(),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(
                    "${serviceTitle(row.service)} — ${if (row.configured) "configured" else "not configured"}",
                    style = MaterialTheme.typography.titleMedium,
                )
                if (row.configured) {
                    Text(row.serverUrl, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    if (row.account.isNotEmpty()) {
                        Text(row.account, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                }
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Button(onClick = {
                        editingService = row.service
                        serverUrlField = row.serverUrl
                        accountField = row.account
                        secretField = ""
                    }) {
                        Text(if (row.configured) "Edit" else "Configure")
                    }
                    if (row.configured) {
                        Button(onClick = { send(removeRequest(row.service), closeForms = true) }) {
                            Text("Remove")
                        }
                    }
                }
                if (editingService == row.service) {
                    SettingsTextField("Server URL", serverUrlField) { serverUrlField = it }
                    when (row.service) {
                        "audiobookshelf" ->
                            SettingsTextField("API key", secretField, obscure = true) { secretField = it }
                        else -> {
                            SettingsTextField("Username", accountField) { accountField = it }
                            SettingsTextField("Password", secretField, obscure = true) { secretField = it }
                        }
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Button(onClick = {
                            send(
                                saveRequest(
                                    service = row.service,
                                    serverUrl = serverUrlField,
                                    username = accountField,
                                    secret = secretField,
                                ),
                                closeForms = true,
                            )
                        }) {
                            Text("Save")
                        }
                        Button(onClick = { editingService = null }) {
                            Text("Cancel")
                        }
                    }
                }
            }
        }

        Text("Feeds", style = MaterialTheme.typography.titleMedium)
        snapshot?.feeds?.forEach { feed ->
            Column(
                Modifier.fillMaxWidth(),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(feed.name)
                Text(
                    "${feed.url} (${feed.kind})",
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Button(onClick = {
                        feedFormOpen = true
                        editingFeedUrl = feed.url
                        feedNameField = feed.name
                        feedUrlField = feed.url
                        feedKind = feed.kind
                    }) {
                        Text("Edit")
                    }
                    Button(onClick = {
                        send(removeRequest("feeds", feed.url), closeForms = true)
                    }) {
                        Text("Remove")
                    }
                }
            }
        }
        if (feedFormOpen) {
            SettingsTextField("Name (optional)", feedNameField) { feedNameField = it }
            SettingsTextField("Feed URL", feedUrlField) { feedUrlField = it }
            Button(onClick = { feedKind = if (feedKind == "audio") "video" else "audio" }) {
                Text("Entries play as: $feedKind")
            }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Button(onClick = {
                    send(
                        saveFeedRequest(feedNameField, feedUrlField, feedKind),
                        closeForms = true,
                    )
                }) {
                    Text("Save")
                }
                Button(onClick = {
                    feedFormOpen = false
                    editingFeedUrl = ""
                }) {
                    Text("Cancel")
                }
            }
        } else {
            Button(onClick = {
                feedFormOpen = true
                editingFeedUrl = ""
                feedNameField = ""
                feedUrlField = ""
                feedKind = "video"
            }) {
                Text("Add feed")
            }
        }
    }
}

/**
 * Runs one [MbvBridge.configJson] request off the UI thread; the
 * `{"error": ...}` envelope becomes a failure carrying the daemon's message.
 */
private suspend fun configRequest(requestJson: String): Result<JSONObject> =
    withContext(Dispatchers.IO) {
        runCatching {
            val response = JSONObject(MbvBridge.configJson(requestJson))
            val error = response.optString("error")
            if (error.isNotEmpty()) {
                throw IllegalStateException(error)
            }
            response
        }
    }

/** The device's site-local IPv4 address, the one desktop Clients reach `mbvd` on. */
private fun lanIpv4(): String? = runCatching {
    NetworkInterface.getNetworkInterfaces().asSequence()
        .filter { network -> network.isUp && !network.isLoopback }
        .flatMap { network -> Collections.list(network.inetAddresses).asSequence() }
        .filterIsInstance<Inet4Address>()
        .firstOrNull { address -> address.isSiteLocalAddress }
        ?.hostAddress
}.getOrNull()

private fun serviceTitle(service: String): String = when (service) {
    "emby" -> "Emby"
    "audiobookshelf" -> "Audiobookshelf"
    "subsonic" -> "Subsonic"
    else -> service
}

/** One `save` request for a remote Service. */
private fun saveRequest(
    service: String,
    serverUrl: String,
    username: String,
    secret: String,
): String = JSONObject().apply {
    put("op", "save")
    put("service", service)
    put("serverUrl", serverUrl)
    put("username", username)
    put("password", secret)
    put("apiKey", secret)
}.toString()

/** One `save` request for a Feed subscription. */
private fun saveFeedRequest(name: String, url: String, kind: String): String = JSONObject().apply {
    put("op", "save")
    put("service", "feeds")
    put("name", name)
    put("url", url)
    put("kind", kind)
}.toString()

/** One `remove` request; Feeds additionally name the feed URL. */
private fun removeRequest(service: String, url: String = ""): String = JSONObject().apply {
    put("op", "remove")
    put("service", service)
    if (url.isNotEmpty()) {
        put("url", url)
    }
}.toString()

private inline fun <T> JSONArray?.mapRows(map: (JSONObject) -> T): List<T> {
    if (this == null) {
        return emptyList()
    }
    return (0 until length()).map { index -> map(getJSONObject(index)) }
}

/** The `SettingsSnapshot` the bridge returned, as the rows the screen lists. */
private fun parseSnapshot(response: JSONObject): SettingsSnapshotUi = SettingsSnapshotUi(
    services = response.optJSONArray("services").mapRows { row ->
        ServiceUi(
            service = row.optString("service"),
            configured = row.optBoolean("configured"),
            serverUrl = row.optString("serverUrl"),
            account = row.optString("account"),
        )
    },
    feeds = response.optJSONArray("feeds").mapRows { row ->
        FeedUi(
            name = row.optString("name"),
            url = row.optString("url"),
            kind = row.optString("kind"),
        )
    },
)

/** One labeled single-line text field; the only text input on a D-pad TV screen. */
@Composable
private fun SettingsTextField(
    label: String,
    value: String,
    modifier: Modifier = Modifier,
    obscure: Boolean = false,
    onValueChange: (String) -> Unit,
) {
    var focused by remember { mutableStateOf(false) }
    val shape = RoundedCornerShape(6.dp)
    Column(modifier, verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Text(
            label,
            color = MaterialTheme.colorScheme.onSurface,
            style = MaterialTheme.typography.labelLarge,
        )
        BasicTextField(
            value = value,
            onValueChange = onValueChange,
            singleLine = true,
            textStyle = TextStyle(color = MaterialTheme.colorScheme.onSurface),
            cursorBrush = SolidColor(MaterialTheme.colorScheme.onSurface),
            visualTransformation =
                if (obscure) PasswordVisualTransformation() else VisualTransformation.None,
            modifier = Modifier
                .fillMaxWidth()
                .onFocusChanged { focused = it.isFocused }
                .background(MaterialTheme.colorScheme.surfaceVariant, shape)
                .border(
                    width = if (focused) 2.dp else 1.dp,
                    color = if (focused) {
                        MaterialTheme.colorScheme.primary
                    } else {
                        MaterialTheme.colorScheme.border
                    },
                    shape = shape,
                )
                .padding(8.dp),
        )
    }
}
