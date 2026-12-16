package io.github.slatkin.mbv

/**
 * Kotlin wrapper over `libmbv_android`'s JSON-over-JNI entry points (design D6).
 *
 * Each function takes and returns UTF-8 JSON strings, matching the Rust symbols
 * `Java_io_github_slatkin_mbv_MbvBridge_{startDaemon,stopDaemon,daemonStatusJson,
 * configJson}` in `crates/mbv-android`. A lifecycle answer is either
 * the status JSON (`listen`, `running`, `services`) or the
 * `{"error": ...}` envelope.
 */
object MbvBridge {
    init {
        System.loadLibrary("mbv_android")
    }

    /**
     * Starts the in-process `mbvd` with the app's private paths and returns its
     * status JSON; a second call reports the running daemon unchanged.
     */
    external fun startDaemon(
        configDir: String,
        stateDir: String,
        cacheDir: String,
        runtimeDir: String,
        mpvSocketPath: String,
        caBundlePath: String,
    ): String

    /** Stops the daemon and returns its final status JSON. */
    external fun stopDaemon(): String

    /** The daemon's listen address, running state, and active Services. */
    external fun daemonStatusJson(): String

    /** The Emby settings snapshot after the request applied, or the error envelope. */
    external fun configJson(requestJson: String): String

    /**
     * Fetches raw stage artwork bytes for [slotId] (or the active slot when
     * `slotId <= 0`) using the embedded daemon's live Service credentials, or
     * returns `null` when no artwork is available.
     */
    external fun activeArtworkBytes(slotId: Long): ByteArray?
}
