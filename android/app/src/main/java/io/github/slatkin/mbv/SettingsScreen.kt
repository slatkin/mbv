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
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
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
import org.json.JSONObject

/** The Emby section of the settings snapshot (`crates/mbv-android`). */
internal data class EmbyStatusUi(
    val configured: Boolean,
    val serverUrl: String,
    val account: String,
)

internal const val SNAPSHOT_REQUEST = "{\"op\":\"snapshot\"}"
private const val REMOVE_EMBY_REQUEST = "{\"op\":\"remove\"}"

/**
 * The `mbvd` Settings destination (design D7, D8): Emby receiver configuration
 * through [MbvBridge.configJson] (persisted via `mbv-config`), a temporary LAN
 * web setup server, the LAN address readout a desktop Client needs to attach to
 * `mbvd`'s TCP `ctrl` port, and the snapclient server.
 */
@Composable
fun SettingsScreen(ctrlClient: CtrlClient, modifier: Modifier = Modifier) {
    var emby by remember { mutableStateOf<EmbyStatusUi?>(null) }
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
            snapclientHandler = { request -> SnapclientWebHandler.handle(request) },
            onSnapshotUpdated = { responseJson ->
                scope.launch {
                    runCatching { parseEmbyStatus(JSONObject(responseJson)) }
                        .onSuccess { updated ->
                            emby = updated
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

    var editingEmby by remember { mutableStateOf(false) }
    var serverUrlField by remember { mutableStateOf("") }
    var usernameField by remember { mutableStateOf("") }
    var passwordField by remember { mutableStateOf("") }

    fun send(requestJson: String, closeForm: Boolean) {
        if (busy) return
        busy = true
        scope.launch {
            configRequest(requestJson)
                .onSuccess { response ->
                    emby = parseEmbyStatus(response)
                    errorMessage = null
                    if (closeForm) {
                        editingEmby = false
                        passwordField = ""
                    }
                }
                .onFailure { failure ->
                    errorMessage = failure.message ?: "the settings request failed"
                }
            busy = false
        }
    }

    LaunchedEffect(Unit) {
        listen = daemonListen()
        configRequest(SNAPSHOT_REQUEST).fold(
            onSuccess = { response ->
                if (listen.isEmpty()) listen = response.optString("daemonTcpListen")
                emby = parseEmbyStatus(response)
            },
            onFailure = { failure -> errorMessage = failure.message ?: "the settings snapshot failed" },
        )
    }

    val lanIp = rememberLanIp()
    val ctrlAddress = lanCtrlAddress(lanIp, listen)

    Column(
        modifier = modifier
            .fillMaxSize()
            .background(MaterialTheme.colorScheme.background)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 32.dp, vertical = 24.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Text("mbvd Settings", style = MaterialTheme.typography.headlineMedium)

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
                    "Open this address on the same network to configure Emby without typing on the remote. Stops automatically when you leave Settings.",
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
                "Connect a desktop mbv Client to this mbvd receiver",
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Text(
                when {
                    ctrlAddress != null -> ctrlAddress
                    listen.isNotEmpty() -> "mbvd ctrl listen: $listen"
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

        val currentEmby = emby
        Column(
            Modifier.fillMaxWidth(),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Text(
                "Emby — ${if (currentEmby?.configured == true) "configured" else "not configured"}",
                style = MaterialTheme.typography.titleMedium,
            )
            Text(
                "Only Emby requires a login here so desktop mbv can discover this receiver. Audiobookshelf, Subsonic, and Feeds credentials ride along automatically when you queue from desktop mbv.",
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            if (currentEmby?.configured == true) {
                Text(currentEmby.serverUrl, color = MaterialTheme.colorScheme.onSurfaceVariant)
                if (currentEmby.account.isNotEmpty()) {
                    Text(currentEmby.account, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Button(onClick = {
                    editingEmby = true
                    serverUrlField = currentEmby?.serverUrl.orEmpty()
                    usernameField = currentEmby?.account.orEmpty()
                    passwordField = ""
                }) {
                    Text(if (currentEmby?.configured == true) "Edit" else "Configure")
                }
                if (currentEmby?.configured == true) {
                    Button(onClick = { send(REMOVE_EMBY_REQUEST, closeForm = true) }) {
                        Text("Remove")
                    }
                }
            }
            if (editingEmby) {
                SettingsTextField("Server URL", serverUrlField) { serverUrlField = it }
                SettingsTextField("Username", usernameField) { usernameField = it }
                SettingsTextField("Password", passwordField, obscure = true) { passwordField = it }
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Button(onClick = {
                        send(
                            saveEmbyRequest(
                                serverUrl = serverUrlField,
                                username = usernameField,
                                password = passwordField,
                            ),
                            closeForm = true,
                        )
                    }) {
                        Text("Save")
                    }
                    Button(onClick = { editingEmby = false }) {
                        Text("Cancel")
                    }
                }
            }
        }

        SnapcastSettingsSection()
    }
}

/**
 * The snapclient status, the server in use, and the saved server (design D5,
 * D8): two text fields, Save, and Clear, all through [Snapclient].
 *
 * The fields reset from [Snapclient.settings] whenever the saved server
 * changes, so a save made on the web page shows here at once and a later Save
 * cannot write old values over it. The reset does not touch the fields while
 * the saved server stays the same, so it never interrupts typing.
 */
@Composable
private fun SnapcastSettingsSection() {
    val status by Snapclient.status.collectAsState()
    val saved by Snapclient.settings.saved.collectAsState()
    var hostField by remember { mutableStateOf(saved.host) }
    var portField by remember { mutableStateOf(saved.port.toString()) }
    var portError by remember { mutableStateOf<String?>(null) }

    LaunchedEffect(saved) {
        hostField = saved.host
        portField = saved.port.toString()
        portError = null
    }

    fun save() {
        val port = portField.trim().ifEmpty { "1704" }.toIntOrNull()
        if (port == null || port !in 1..65535) {
            portError = "Enter a port from 1 to 65535."
            return
        }
        portError = null
        Snapclient.settings.save(hostField, port)
    }

    Column(
        Modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Text("Snapcast", style = MaterialTheme.typography.titleMedium)
        Text(
            snapclientStatusText(status),
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        SettingsTextField("Snapcast server host", hostField) { hostField = it }
        SettingsTextField("Snapcast server port", portField) { portField = it }
        portError?.let { message ->
            Text(message, color = MaterialTheme.colorScheme.error)
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Button(onClick = { save() }) {
                Text("Save")
            }
            Button(onClick = { Snapclient.settings.clear() }) {
                Text("Clear")
            }
        }
    }
}

/**
 * The snapclient status and the server in use, as one line for the screens
 * (design D8). The server shows only when the snapclient knows one.
 */
internal fun snapclientStatusText(status: SnapclientStatus): String = when (status) {
    SnapclientStatus.NoServer -> "No server"
    is SnapclientStatus.Connecting -> "Connecting — ${status.server}"
    is SnapclientStatus.Connected -> "Connected — ${status.server}"
}

/**
 * Runs one [MbvBridge.configJson] request off the UI thread; the
 * `{"error": ...}` envelope becomes a failure carrying the daemon's message.
 */
internal suspend fun configRequest(requestJson: String): Result<JSONObject> =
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

/** The embedded daemon's TCP `ctrl` listen address, or empty when unknown. */
internal suspend fun daemonListen(): String = runCatching {
    withContext(Dispatchers.IO) { JSONObject(MbvBridge.daemonStatusJson()).optString("listen") }
}.getOrDefault("")

/** `ip:port` for desktop Clients, when both halves are known. */
internal fun lanCtrlAddress(lanIp: String?, listen: String): String? {
    val port = listen.substringAfterLast(':')
    return if (lanIp != null && port.isNotEmpty()) "$lanIp:$port" else null
}

/** [lanIpv4], read off the UI thread. */
@Composable
internal fun rememberLanIp(): String? {
    val lanIp by produceState<String?>(null) {
        value = withContext(Dispatchers.IO) { lanIpv4() }
    }
    return lanIp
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

/** One `save` request for Emby configuration. */
private fun saveEmbyRequest(
    serverUrl: String,
    username: String,
    password: String,
): String = JSONObject().apply {
    put("op", "save")
    put("serverUrl", serverUrl)
    put("username", username)
    put("password", password)
}.toString()

/** The Emby status returned in the `MbvBridge.configJson` snapshot. */
internal fun parseEmbyStatus(response: JSONObject): EmbyStatusUi {
    val emby = response.optJSONObject("emby")
    return EmbyStatusUi(
        configured = emby?.optBoolean("configured") ?: false,
        serverUrl = emby?.optString("serverUrl").orEmpty(),
        account = emby?.optString("account").orEmpty(),
    )
}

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
