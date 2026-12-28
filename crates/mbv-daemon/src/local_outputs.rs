//! What the Local run entry's hooks give the run: this machine's output
//! devices, and the capabilities the hooks imply.

use crate::OutputDeviceHost;
use crate::ctrl::Capability;
use crate::runtime_hooks::LocalOutputHooks;

/// What the Local entry's hooks give this run. The capabilities follow the
/// hooks, not their contents: a host that failed to start is `None` and
/// travels as an unreachable state in the event, so only a runtime that
/// supplies no hooks at all — the packaged `mbvd` — advertises nothing
/// (output-priority design D6, owner-publishes-remote-mpris design D5).
pub(crate) struct LocalOutputs {
    /// Whether the hooks exist, so the Hello advertises `output-devices` and
    /// `remote-follow`.
    pub(crate) local_hooks: Capability,
    pub(crate) host: Option<Box<dyn OutputDeviceHost>>,
}

/// Takes this run's output host out of the Local entry's hooks, and answers
/// the capabilities they imply.
pub(crate) fn take(hooks: Option<&mut LocalOutputHooks>) -> LocalOutputs {
    let Some(hooks) = hooks else {
        return LocalOutputs {
            local_hooks: Capability::Unsupported,
            host: None,
        };
    };
    LocalOutputs {
        local_hooks: Capability::Supported,
        host: hooks.output_devices.take(),
    }
}
