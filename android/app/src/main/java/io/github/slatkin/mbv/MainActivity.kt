package io.github.slatkin.mbv

import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.ServiceConnection
import android.os.Bundle
import android.os.IBinder
import android.util.Log
import android.view.Surface
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.List
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Settings
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.tv.material3.DrawerValue
import androidx.tv.material3.Icon
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.NavigationDrawer
import androidx.tv.material3.NavigationDrawerItem
import androidx.tv.material3.Text
import androidx.tv.material3.rememberDrawerState

/**
 * The `mbvd` Android TV receiver's single `ComponentActivity` (design D7).
 *
 * `onCreate` starts and binds [MpvService], opens the [CtrlClient] connection
 * to the in-process `mbvd`, and hosts the Compose shell: a full-screen video
 * `SurfaceView` behind the receiver UI. While playback is active the shell
 * shows only the video surface or album art, with no navigation or controls.
 * When idle it shows a top-level `NavigationDrawer` with Now Playing, Queue,
 * and Settings. The surface's `SurfaceHolder.Callback` hands the `Surface` to
 * [MpvService] (`attachSurface`/`detachSurface`), covering both orders of
 * surface creation versus binder arrival.
 */
class MainActivity : ComponentActivity() {
    private var mpvBinder: MpvService.LocalBinder? = null
    private var currentSurface: Surface? = null
    private var currentSurfaceSize: Pair<Int, Int>? = null
    private var ctrlClient: CtrlClient? = null
    private var userInteractionNonce by mutableLongStateOf(0L)
    private var serviceBound: Boolean = false

    private val serviceConnection = object : ServiceConnection {
        override fun onServiceConnected(name: ComponentName, service: IBinder) {
            val binder = service as MpvService.LocalBinder
            mpvBinder = binder
            currentSurface?.let(binder::attachSurface)
            currentSurfaceSize?.let { (width, height) -> binder.resizeSurface(width, height) }
        }

        override fun onServiceDisconnected(name: ComponentName) {
            mpvBinder = null
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val client = CtrlClient(CtrlClient.socketFileFor(filesDir), appVersion())
        ctrlClient = client
        client.start()
        try {
            startForegroundService(Intent(this, MpvService::class.java))
        } catch (error: Exception) {
            Log.w(TAG, "foreground service start refused", error)
        }
        serviceBound = bindService(
            Intent(this, MpvService::class.java),
            serviceConnection,
            Context.BIND_AUTO_CREATE,
        )
        setContent {
            MbvTheme {
                MbvApp(
                    ctrlClient = client,
                    userInteractionNonce = userInteractionNonce,
                    onSurfaceReady = ::onSurfaceReady,
                    onSurfaceResized = ::onSurfaceResized,
                    onSurfaceGone = ::onSurfaceGone,
                    onKeepScreenOnChanged = ::setKeepScreenOn,
                )
            }
        }
    }

    override fun onUserInteraction() {
        super.onUserInteraction()
        userInteractionNonce++
    }

    override fun onDestroy() {
        if (serviceBound) {
            unbindService(serviceConnection)
            serviceBound = false
        }
        ctrlClient?.close()
        ctrlClient = null
        super.onDestroy()
    }

    private fun onSurfaceReady(surface: Surface) {
        currentSurface = surface
        mpvBinder?.attachSurface(surface)
    }

    private fun onSurfaceResized(width: Int, height: Int) {
        currentSurfaceSize = width to height
        mpvBinder?.resizeSurface(width, height)
    }

    private fun onSurfaceGone() {
        currentSurface = null
        currentSurfaceSize = null
        mpvBinder?.detachSurface()
    }

    private fun setKeepScreenOn(keepOn: Boolean) {
        if (keepOn) {
            window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        } else {
            window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        }
    }

    private companion object {
        const val TAG = "mbv"
    }
}

/** The installed app's version name, as the ctrl `Hello` reports it. */
internal fun Context.appVersion(): String =
    packageManager.getPackageInfo(packageName, 0).versionName ?: "unknown"

/** One top-level `NavigationDrawer` destination (design D7). */
private enum class Destination(val label: String, val icon: ImageVector) {
    NowPlaying("Now Playing", Icons.Default.PlayArrow),
    Queue("Queue", Icons.AutoMirrored.Filled.List),
    Settings("Settings", Icons.Default.Settings),
}

@Composable
private fun MbvApp(
    ctrlClient: CtrlClient,
    userInteractionNonce: Long,
    onSurfaceReady: (Surface) -> Unit,
    onSurfaceResized: (Int, Int) -> Unit,
    onSurfaceGone: () -> Unit,
    onKeepScreenOnChanged: (Boolean) -> Unit,
    modifier: Modifier = Modifier,
) {
    var selectedIndex by rememberSaveable { mutableIntStateOf(Destination.NowPlaying.ordinal) }
    val drawerState = rememberDrawerState(DrawerValue.Closed)
    val status by ctrlClient.status.collectAsState()
    val activeSlotId by ctrlClient.activeSlotId.collectAsState()
    val connectionState by ctrlClient.connectionState.collectAsState()
    val isActive = activeSlotId != null || (status?.active ?: false)
    val videoActive = isActive &&
        (status?.videoHeight ?: 0L) > 0L &&
        !(status?.videoIsImage ?: false)
    val keepScreenOn = videoActive && !(status?.paused ?: false)

    DisposableEffect(keepScreenOn) {
        onKeepScreenOnChanged(keepScreenOn)
        onDispose {
            onKeepScreenOnChanged(false)
        }
    }

    LaunchedEffect(isActive) {
        if (isActive) {
            selectedIndex = Destination.NowPlaying.ordinal
            drawerState.setValue(DrawerValue.Closed)
        }
    }
    Box(modifier = modifier.fillMaxSize()) {
        MpvSurface(
            onSurfaceReady = onSurfaceReady,
            onSurfaceResized = onSurfaceResized,
            onSurfaceGone = onSurfaceGone,
            modifier = Modifier.fillMaxSize(),
        )
        if (isActive) {
            PlaybackScreen(
                status = status,
                activeSlotId = activeSlotId,
                userInteractionNonce = userInteractionNonce,
                modifier = Modifier.fillMaxSize(),
            )
        } else {
            NavigationDrawer(
                drawerState = drawerState,
                drawerContent = {
                    Column(
                        Modifier
                            .fillMaxHeight()
                            .background(MaterialTheme.colorScheme.surface)
                            .padding(horizontal = 16.dp),
                    ) {
                        Destination.entries.forEachIndexed { index, destination ->
                            NavigationDrawerItem(
                                selected = selectedIndex == index,
                                onClick = {
                                    selectedIndex = index
                                    drawerState.setValue(DrawerValue.Closed)
                                },
                                leadingContent = {
                                    Icon(destination.icon, contentDescription = null)
                                },
                                content = { Text(destination.label) },
                                modifier = Modifier.padding(vertical = 4.dp),
                            )
                        }
                    }
                },
            ) {
                Box(Modifier.fillMaxSize()) {
                    when (Destination.entries[selectedIndex]) {
                        Destination.NowPlaying -> NowPlayingScreen(
                            connectionState = connectionState,
                            onOpenSettings = {
                                selectedIndex = Destination.Settings.ordinal
                            },
                        )
                        Destination.Queue -> QueueScreen(ctrlClient)
                        Destination.Settings -> SettingsScreen(ctrlClient)
                    }
                }
            }
        }
        DisplaySleepOverlay(
            enabled = !isActive,
            userInteractionNonce = userInteractionNonce,
        )
    }
}

/**
 * The video layer: a `SurfaceView` behind the receiver content whose
 * `SurfaceHolder.Callback` attaches and detaches the `Surface` on
 * [MpvService].
 */
@Composable
private fun MpvSurface(
    onSurfaceReady: (Surface) -> Unit,
    onSurfaceResized: (Int, Int) -> Unit,
    onSurfaceGone: () -> Unit,
    modifier: Modifier = Modifier,
) {
    AndroidView(
        modifier = modifier,
        factory = { context ->
            SurfaceView(context).apply {
                holder.addCallback(object : SurfaceHolder.Callback {
                    override fun surfaceCreated(holder: SurfaceHolder) {
                        onSurfaceReady(holder.surface)
                    }

                    override fun surfaceChanged(
                        holder: SurfaceHolder,
                        format: Int,
                        width: Int,
                        height: Int,
                    ) {
                        onSurfaceResized(width, height)
                    }

                    override fun surfaceDestroyed(holder: SurfaceHolder) {
                        onSurfaceGone()
                    }
                })
            }
        },
    )
}
