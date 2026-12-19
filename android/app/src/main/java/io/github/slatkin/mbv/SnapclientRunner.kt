package io.github.slatkin.mbv

import android.content.Context
import android.media.AudioManager
import android.net.wifi.WifiManager
import android.os.Build
import android.os.PowerManager
import android.util.Log
import java.io.BufferedReader
import java.io.File
import java.io.IOException
import java.io.InputStreamReader
import java.util.concurrent.Executors
import java.util.concurrent.RejectedExecutionException
import java.util.concurrent.ScheduledExecutorService
import java.util.concurrent.ScheduledFuture
import java.util.concurrent.ThreadFactory
import java.util.concurrent.TimeUnit

/**
 * Runs the `snapclient` child process and keeps [Snapclient.status] current
 * (design D1, D2, D3, D4).
 *
 * [start] runs the process for the selected server. The selection is the saved
 * server of [Snapclient.settings] when the user saved one. It is the first
 * server that [SnapcastDiscovery] reports when the user saved no server, and
 * discovery then runs until the runner stops or the user saves a server. When
 * the selected server changes, the runner stops the process and starts it again
 * for the new server. When the process exits, the runner starts it again after
 * a fixed delay of [RESTART_DELAY_SECONDS] seconds. When the APK has no
 * `libsnapclient.so` for the device ABI, the runner runs nothing and keeps
 * [Snapclient.status] at [SnapclientStatus.NoServer].
 *
 * While the process runs, the runner holds a partial wake lock and a Wi-Fi
 * lock with no timeout, so that the CPU and the Wi-Fi do not sleep during
 * playback (design D2). [startProcess] takes both locks and [stopProcess]
 * releases them, so an idle runner holds none.
 *
 * All process control and every status write run on one background thread, so
 * that the main thread (settings saves and discovery callbacks) never blocks
 * and start, stop, and restart cannot race.
 *
 * @param context any context. The runner uses the application context.
 */
class SnapclientRunner(context: Context) {
    private val appContext: Context = context.applicationContext
    private val audioManager: AudioManager = appContext.getSystemService(AudioManager::class.java)
    private val powerManager: PowerManager = appContext.getSystemService(PowerManager::class.java)
    private val wifiManager: WifiManager = appContext.getSystemService(WifiManager::class.java)
    private val control: ScheduledExecutorService =
        Executors.newSingleThreadScheduledExecutor(controlThreadFactory())

    private val discovery = SnapcastDiscovery(appContext) { host, port ->
        // This callback runs on the main thread: hand the work to the runner.
        post { onDiscovered(host, port) }
    }

    // The listener this runner installs. [teardown] clears it only when it is
    // still installed, because the stop of an old runner can finish after the
    // start of a new one.
    private val settingsListener: () -> Unit = { post { applySelection() } }

    // These fields belong to the control thread. The reader thread reads
    // process only to drop a line of a process that already stopped.
    private var started = false
    private var available = false
    @Volatile
    private var process: Process? = null
    private var reader: Thread? = null
    private var restart: ScheduledFuture<*>? = null
    private var selection: Selection? = null
    private var discovered: Selection? = null
    private var wakeLock: PowerManager.WakeLock? = null
    private var wifiLock: WifiManager.WifiLock? = null

    /**
     * Starts the process for the selected server, or discovery when the user
     * saved no server. Does nothing when the runner already runs.
     */
    fun start() {
        Snapclient.setOnSettingsChanged(settingsListener)
        post { begin() }
    }

    /**
     * Stops the process, discovery, and the runner thread. Stopping the process
     * releases both locks. Does nothing when the runner does not run.
     */
    fun stop() {
        val posted = post {
            teardown()
            control.shutdown()
        }
        if (!posted) Log.i(TAG, "runner did not run")
    }

    /** Runs [command] on the control thread. Returns false when the runner stopped. */
    private fun post(command: () -> Unit): Boolean =
        try {
            control.execute(command)
            true
        } catch (error: RejectedExecutionException) {
            false
        }

    private fun begin() {
        if (started) return
        started = true
        val binary = binary()
        if (!binary.exists()) {
            // A build without the Snapcast CMake target packs no binary, so the
            // runner stays off instead of failing a start every 2 seconds.
            Log.i(TAG, "no $BINARY_NAME for this ABI, snapclient stays off")
            setStatus(SnapclientStatus.NoServer)
            return
        }
        available = true
        applySelection()
    }

    /**
     * Starts, keeps, or stops the process for the selected server. It restarts
     * only when the selection changed, because a save can report itself twice.
     */
    private fun applySelection() {
        if (!started || !available) return
        val saved = Snapclient.settings.saved.value
        val wanted = if (saved.host.isNotEmpty()) {
            discovery.stop()
            discovered = null
            Selection(saved.host, saved.port)
        } else {
            discovery.start()
            discovered
        }
        if (wanted == null) {
            stopProcess()
            selection = null
            setStatus(SnapclientStatus.NoServer)
            return
        }
        if (wanted == selection) return
        selection = wanted
        stopProcess()
        startProcess(wanted)
    }

    private fun onDiscovered(host: String, port: Int) {
        // A callback that was already posted arrives after the user saved a
        // host: its server is stale and must not be used after a Clear.
        if (!started || Snapclient.settings.saved.value.host.isNotEmpty()) return
        discovered = Selection(host, port)
        applySelection()
    }

    private fun startProcess(server: Selection) {
        val binary = binary()
        val audio = audioProperties()
        val builder = ProcessBuilder(commandLine(binary, server, audio)).redirectErrorStream(true)
        if (audio != null) {
            val environment = builder.environment()
            environment["SAMPLE_RATE"] = audio.first
            environment["FRAMES_PER_BUFFER"] = audio.second
        }
        setStatus(SnapclientStatus.Connecting(server.label))
        val running = try {
            builder.start()
        } catch (error: IOException) {
            Log.e(TAG, "could not start $binary", error)
            // No process runs, so nothing needs the locks: drop them here, and
            // the retry takes them again only when it starts a process.
            releaseLocks()
            scheduleRestart()
            return
        }
        Log.i(TAG, "started ${binary.name} for ${server.label}")
        process = running
        acquireLocks()
        reader = Thread({ read(running, server) }, "snapclient-out").apply {
            isDaemon = true
            start()
        }
    }

    private fun commandLine(
        binary: File,
        server: Selection,
        audio: Pair<String, String>?,
    ): List<String> {
        val sampleFormat = if (audio == null) DEFAULT_SAMPLE_FORMAT else "${audio.first}:*:*"
        return listOf(
            binary.absolutePath,
            "--hostID", Snapclient.settings.hostId,
            "--player", PLAYER,
            "--sampleformat", sampleFormat,
            "--logfilter", LOG_FILTER,
            "tcp://${server.host}:${server.port}",
        )
    }

    /** The executable that the APK puts in `nativeLibraryDir` (design D7). */
    private fun binary(): File = File(appContext.applicationInfo.nativeLibraryDir, BINARY_NAME)

    /**
     * The device output sample rate and frames per buffer, or null when the
     * device does not report them.
     */
    private fun audioProperties(): Pair<String, String>? {
        val rate = audioManager.getProperty(AudioManager.PROPERTY_OUTPUT_SAMPLE_RATE)
        val frames = audioManager.getProperty(AudioManager.PROPERTY_OUTPUT_FRAMES_PER_BUFFER)
        return if (rate.isNullOrEmpty() || frames.isNullOrEmpty()) null else rate to frames
    }

    /** The reader thread: maps each stdout line to a status, then reports the exit. */
    private fun read(running: Process, server: Selection) {
        try {
            BufferedReader(InputStreamReader(running.inputStream)).use { lines ->
                while (true) {
                    val line = lines.readLine() ?: break
                    Log.d(TAG, "snapclient: $line")
                    report(line, server, running)
                }
            }
        } catch (error: IOException) {
            Log.w(TAG, "could not read the snapclient output", error)
        }
        try {
            running.waitFor()
        } catch (error: InterruptedException) {
            Thread.currentThread().interrupt()
            return
        }
        post { onProcessExited(running) }
    }

    /**
     * Maps one stdout line to the status of design D4. The reader thread posts
     * the change to the control thread, which applies it only while [owner] is
     * still the running process. Thus a late line of a stopping process cannot
     * write the status of its successor.
     */
    private fun report(line: String, server: Selection, owner: Process) {
        if (process !== owner) return
        val label = server.label
        val status = when {
            line.contains(MARKER_CONNECTED) -> SnapclientStatus.Connected(label)
            CONNECTING_MARKERS.any { line.contains(it) } ->
                SnapclientStatus.Connecting(label)
            else -> return
        }
        post {
            if (process === owner) setStatus(status)
        }
    }

    private fun onProcessExited(running: Process) {
        if (process !== running) return
        process = null
        reader = null
        val server = selection ?: return
        Log.i(TAG, "snapclient exited, restart in $RESTART_DELAY_SECONDS s")
        setStatus(SnapclientStatus.Connecting(server.label))
        scheduleRestart()
    }

    private fun scheduleRestart() {
        restart?.cancel(false)
        restart = control.schedule({ restartProcess() }, RESTART_DELAY_SECONDS, TimeUnit.SECONDS)
    }

    private fun restartProcess() {
        restart = null
        if (!started || process != null) return
        val server = selection ?: return
        startProcess(server)
    }

    /**
     * Kills the process, joins its reader thread, cancels a pending restart,
     * and releases both locks.
     */
    private fun stopProcess() {
        restart?.cancel(false)
        restart = null
        val running = process
        process = null
        val readerThread = reader
        reader = null
        releaseLocks()
        if (running == null) return
        running.destroy()
        if (readerThread == null) return
        readerThread.join(JOIN_MILLIS)
        if (readerThread.isAlive) {
            running.destroyForcibly()
            readerThread.join(JOIN_MILLIS)
        }
    }

    private fun teardown() {
        started = false
        selection = null
        discovered = null
        stopProcess()
        discovery.stop()
        Snapclient.clearOnSettingsChanged(settingsListener)
        setStatus(SnapclientStatus.NoServer)
    }

    /**
     * Takes both locks. It does nothing when they are already held, so a
     * restart cannot stack them.
     */
    private fun acquireLocks() {
        if (wakeLock == null) {
            wakeLock = powerManager.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "$TAG:snapclient")
                .apply {
                    setReferenceCounted(false)
                    acquire()
                }
        }
        if (wifiLock == null) {
            val mode = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                WifiManager.WIFI_MODE_FULL_LOW_LATENCY
            } else {
                WifiManager.WIFI_MODE_FULL_HIGH_PERF
            }
            wifiLock = wifiManager.createWifiLock(mode, "$TAG:snapclient").apply {
                setReferenceCounted(false)
                acquire()
            }
        }
    }

    /**
     * Releases both locks when they are held and forgets them, so a second
     * call does nothing.
     */
    private fun releaseLocks() {
        wakeLock?.let { if (it.isHeld) it.release() }
        wakeLock = null
        wifiLock?.let { if (it.isHeld) it.release() }
        wifiLock = null
    }

    private fun setStatus(status: SnapclientStatus) {
        if (Snapclient.status.value == status) return
        Log.i(TAG, "snapclient status $status")
        Snapclient.status.value = status
    }

    /** One selected Snapcast server: the endpoint that the process connects to. */
    private data class Selection(val host: String, val port: Int) {
        /** The server as `host:port`, as [SnapclientStatus] carries it. */
        val label: String get() = "$host:$port"
    }

    private companion object {
        const val TAG = "mbv"

        /** The executable name in `nativeLibraryDir` (design D7). */
        const val BINARY_NAME = "libsnapclient.so"

        /** The Snapcast default player on Android (design D1). */
        const val PLAYER = "oboe"

        /** Logs the info level and above, because D4 reads the info lines. */
        const val LOG_FILTER = "*:info"

        /** Lets the device pick the sample format when it reports no output format. */
        const val DEFAULT_SAMPLE_FORMAT = "*:*:*"

        /** The fixed delay before a restart, so that a bad argument cannot loop tight. */
        const val RESTART_DELAY_SECONDS = 2L

        /** The longest time that [stopProcess] waits for the reader thread. */
        const val JOIN_MILLIS = 2_000L

        /** The line that snapclient logs after the server answers the Hello. */
        const val MARKER_CONNECTED = "ServerSettings - buffer:"

        /**
         * The lines that show a lost or failing connection (design D4). The
         * `Error:` marker also carries the log tag of the line that the
         * controller writes, because a warning of another component can
         * contain the same text.
         */
        val CONNECTING_MARKERS = listOf(
            "Reconnecting",
            "(Controller) Error: ",
            "Error receiving next message",
            "Time sync request failed",
        )

        fun controlThreadFactory(): ThreadFactory = ThreadFactory { runnable ->
            Thread(runnable, "snapclient-control").apply { isDaemon = true }
        }
    }
}
