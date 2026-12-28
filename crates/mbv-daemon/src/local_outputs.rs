//! What the Local run entry's hooks give the run: this machine's output
//! devices, what the Owner follows, and the capabilities the hooks imply.

use crate::OutputDeviceHost;
use crate::ctrl::Capability;
use crate::runtime_hooks::LocalOutputHooks;

/// The Player owner this Owner follows, or `None` for no Player owner
/// (owner-publishes-remote-mpris design D5).
pub(crate) type FollowRemoteHook = Box<dyn Fn(Option<String>) + Send>;

/// What the Local entry's hooks give this run. The capabilities follow the
/// hooks, not their contents: a host that failed to start is `None` and
/// travels as an unreachable state in the event, so only a runtime that
/// supplies no hooks at all — the packaged `mbvd` — advertises nothing and
/// follows nothing (output-priority design D6, owner-publishes-remote-mpris
/// design D5).
pub(crate) struct LocalOutputs {
    /// Whether the hooks exist, so the Hello advertises `output-devices` and
    /// `remote-follow`.
    pub(crate) local_hooks: Capability,
    pub(crate) host: Option<Box<dyn OutputDeviceHost>>,
    pub(crate) follow_remote: Option<FollowRemoteHook>,
}

/// Takes this run's output host and follow hook out of the Local entry's
/// hooks, and answers the capabilities they imply.
pub(crate) fn take(hooks: Option<&mut LocalOutputHooks>) -> LocalOutputs {
    let Some(hooks) = hooks else {
        return LocalOutputs {
            local_hooks: Capability::Unsupported,
            host: None,
            follow_remote: None,
        };
    };
    LocalOutputs {
        local_hooks: Capability::Supported,
        host: hooks.output_devices.take(),
        // The loop holds the hook from here, and nothing reads the entry's
        // copy again: a reference cannot empty a field that is not `Option`.
        follow_remote: Some(std::mem::replace(
            &mut hooks.follow_remote,
            Box::new(|_| {}),
        )),
    }
}
