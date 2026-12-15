//! The JSON-over-JNI entry points Kotlin calls (design D6).
//!
//! Each function takes and returns UTF-8 JSON strings, so the JNI surface stays
//! a handful of symbols instead of a per-type catalogue. The symbol names are
//! the JNI mangling of `io.github.slatkin.mbv.MbvBridge`, the Kotlin object that
//! declares them as `external fun`.

use jni::EnvUnowned;
use jni::errors::{Error, ThrowRuntimeExAndDefault};
use jni::objects::{JClass, JString};

use crate::browse::browse_json;
use crate::daemon::{StartSpec, shared};
use crate::error::BridgeError;
use crate::settings::config_json;

/// `MbvBridge.startDaemon(configDir, stateDir, cacheDir, runtimeDir, mpvSocketPath, caBundlePath)`.
///
/// Returns the daemon status JSON, or the `{"error": ...}` envelope when the
/// daemon could not start.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_slatkin_mbv_MbvBridge_startDaemon<'local>(
    mut unowned: EnvUnowned<'local>,
    _class: JClass<'local>,
    config_dir: JString<'local>,
    state_dir: JString<'local>,
    cache_dir: JString<'local>,
    runtime_dir: JString<'local>,
    mpv_socket: JString<'local>,
    ca_bundle: JString<'local>,
) -> JString<'local> {
    let outcome = unowned.with_env(|env| -> Result<JString<'local>, Error> {
        crate::init_logging();
        let spec = StartSpec {
            config_dir: config_dir.try_to_string(env)?,
            state_dir: state_dir.try_to_string(env)?,
            cache_dir: cache_dir.try_to_string(env)?,
            runtime_dir: runtime_dir.try_to_string(env)?,
            mpv_socket: mpv_socket.try_to_string(env)?,
            ca_bundle: ca_bundle.try_to_string(env)?,
        };
        JString::from_str(env, status_json(shared().start(&spec)))
    });
    outcome.resolve::<ThrowRuntimeExAndDefault>()
}

/// `MbvBridge.stopDaemon()`: stops the daemon, returning its final status.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_slatkin_mbv_MbvBridge_stopDaemon<'local>(
    mut unowned: EnvUnowned<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let outcome = unowned.with_env(|env| -> Result<JString<'local>, Error> {
        JString::from_str(env, shared().stop().to_json())
    });
    outcome.resolve::<ThrowRuntimeExAndDefault>()
}

/// `MbvBridge.daemonStatusJson()`: the daemon's listen address, running state,
/// and active Services, without touching the daemon.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_slatkin_mbv_MbvBridge_daemonStatusJson<'local>(
    mut unowned: EnvUnowned<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let outcome = unowned.with_env(|env| -> Result<JString<'local>, Error> {
        JString::from_str(env, shared().status().to_json())
    });
    outcome.resolve::<ThrowRuntimeExAndDefault>()
}

/// The JSON one lifecycle call answers with: the status, or the error envelope.
fn status_json(result: Result<crate::daemon::DaemonStatus, BridgeError>) -> String {
    match result {
        Ok(status) => status.to_json(),
        Err(error) => error.to_json(),
    }
}

/// `MbvBridge.browseJson(requestJson)`: one Library page over the Service
/// clients, or the `{"error": ...}` envelope.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_slatkin_mbv_MbvBridge_browseJson<'local>(
    mut unowned: EnvUnowned<'local>,
    _class: JClass<'local>,
    request: JString<'local>,
) -> JString<'local> {
    let outcome = unowned.with_env(|env| -> Result<JString<'local>, Error> {
        let request = request.try_to_string(env)?;
        JString::from_str(env, browse_json(&request))
    });
    outcome.resolve::<ThrowRuntimeExAndDefault>()
}

/// `MbvBridge.configJson(requestJson)`: the Settings snapshot after the request
/// applied, or the `{"error": ...}` envelope.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_slatkin_mbv_MbvBridge_configJson<'local>(
    mut unowned: EnvUnowned<'local>,
    _class: JClass<'local>,
    request: JString<'local>,
) -> JString<'local> {
    let outcome = unowned.with_env(|env| -> Result<JString<'local>, Error> {
        let request = request.try_to_string(env)?;
        JString::from_str(env, config_json(&request))
    });
    outcome.resolve::<ThrowRuntimeExAndDefault>()
}
