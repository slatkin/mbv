/// Runtime-only availability of a configured Remote Service.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceState {
    NotConfigured,
    /// The user turned the Service off in `[services]` (change
    /// `per-source-settings-pages`, design D3). A disabled Service starts no
    /// worker and holds no connection, whatever its stored setup says.
    Disabled,
    Connecting,
    Ready,
    NeedsAuthentication,
    Unavailable,
}

impl ServiceState {
    /// The state's label, as the Clients paint it. One mapping, so the
    /// per-Client projections cannot spell a state two ways.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::NotConfigured => "Not configured",
            Self::Disabled => "Disabled",
            Self::Connecting => "Connecting",
            Self::Ready => "Ready",
            Self::NeedsAuthentication => "Needs authentication",
            Self::Unavailable => "Unavailable",
        }
    }
}

/// A monotonically increasing identity for one Remote Service setup.
/// Completion messages must carry the generation they started with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SetupGeneration(u64);

impl SetupGeneration {
    #[must_use]
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    #[must_use]
    pub const fn value(self) -> u64 {
        self.0
    }

    #[must_use]
    pub const fn next(self) -> Self {
        Self(self.0.saturating_add(1))
    }
}

#[cfg(test)]
mod tests {
    use super::ServiceState;
    use rstest::rstest;

    /// Contract: each state paints exactly one label, and a disabled Service
    /// names itself (change `per-source-settings-pages`, design D3).
    #[rstest]
    #[case::not_configured(ServiceState::NotConfigured, "Not configured")]
    #[case::disabled(ServiceState::Disabled, "Disabled")]
    #[case::connecting(ServiceState::Connecting, "Connecting")]
    #[case::ready(ServiceState::Ready, "Ready")]
    #[case::needs_authentication(ServiceState::NeedsAuthentication, "Needs authentication")]
    #[case::unavailable(ServiceState::Unavailable, "Unavailable")]
    fn every_state_has_its_label(#[case] state: ServiceState, #[case] label: &str) {
        assert_eq!(state.label(), label);
    }
}
