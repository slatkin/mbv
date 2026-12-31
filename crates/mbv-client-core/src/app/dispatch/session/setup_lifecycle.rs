//! The one setup lifecycle every Remote Service's Save and Test run through
//! (change `collapse-service-setup-lifecycle`, design D1–D5): the attempt a
//! slot holds, the refusal and saved count its form reports, and the toast each
//! outcome raises. A Service's own completion arm supplies only its commit.

use crate::app::App;
use crate::app::dispatch::notify::ToastSeverity;
use crate::app::state::service_runtime::AttemptGate;
use crate::app::state::service_setup::{
    RunningAttempt, ServiceSetup, SetupAttempt, SetupCompletion, SetupFacts, SetupService,
    SetupSlot, SetupStatus,
};
use crate::forms::FormRefusal;
use mbv_core::service_runtime::{ServiceState, SetupGeneration};
use std::sync::mpsc;
use std::sync::mpsc::TryRecvError;

/// The attempt a slot holds, as a Client reads it.
fn attempt_of<C, E>(slot: &SetupSlot<C, E>) -> SetupAttempt {
    match &slot.attempt {
        None => SetupAttempt::Idle,
        Some(RunningAttempt::Save { .. }) => SetupAttempt::Saving,
        Some(RunningAttempt::Test { .. }) => SetupAttempt::Testing,
    }
}

impl App {
    /// The setup gate of one Remote Service, behind the trait every Service's
    /// runtime implements.
    pub(in crate::app) fn setup_gate(&mut self, service: SetupService) -> &mut dyn AttemptGate {
        match service {
            SetupService::Emby => &mut self.emby_runtime,
            SetupService::Audiobookshelf => &mut self.audiobookshelf_runtime,
            SetupService::Subsonic => &mut self.subsonic_runtime.gate,
            SetupService::Opds => &mut self.opds_runtime.gate,
            SetupService::Snapcast => &mut self.snapcast_runtime.gate,
        }
    }

    /// The facts one Remote Service's setup slot keeps.
    fn setup_facts(&self, service: SetupService) -> &SetupFacts {
        match service {
            SetupService::Emby => &self.setup.emby.facts,
            SetupService::Audiobookshelf => &self.setup.audiobookshelf.facts,
            SetupService::Subsonic => &self.setup.subsonic.facts,
            SetupService::Opds => &self.setup.opds.facts,
            SetupService::Snapcast => &self.setup.snapcast.facts,
        }
    }

    fn setup_facts_mut(&mut self, service: SetupService) -> &mut SetupFacts {
        match service {
            SetupService::Emby => &mut self.setup.emby.facts,
            SetupService::Audiobookshelf => &mut self.setup.audiobookshelf.facts,
            SetupService::Subsonic => &mut self.setup.subsonic.facts,
            SetupService::Opds => &mut self.setup.opds.facts,
            SetupService::Snapcast => &mut self.setup.snapcast.facts,
        }
    }

    /// The attempt one Remote Service's setup slot holds.
    fn setup_attempt(&self, service: SetupService) -> SetupAttempt {
        match service {
            SetupService::Emby => attempt_of(&self.setup.emby),
            SetupService::Audiobookshelf => attempt_of(&self.setup.audiobookshelf),
            SetupService::Subsonic => attempt_of(&self.setup.subsonic),
            SetupService::Opds => attempt_of(&self.setup.opds),
            SetupService::Snapcast => attempt_of(&self.setup.snapcast),
        }
    }

    /// What a Client reads of one Remote Service's setup slot.
    #[must_use]
    pub fn setup_status(&self, service: SetupService) -> SetupStatus {
        let facts = self.setup_facts(service);
        SetupStatus {
            attempt: self.setup_attempt(service),
            refusal: facts.refusal.clone(),
            saved: facts.saved,
        }
    }

    /// Drop the refusal when it names `field`, so the refused field's own
    /// keystroke clears it and a keystroke elsewhere leaves it standing.
    pub fn clear_setup_refusal(&mut self, service: SetupService, field: &str) {
        FormRefusal::clear_in(&mut self.setup_facts_mut(service).refusal, field);
    }

    /// The front half a Save and a Test share: a running attempt on this
    /// Service ignores the request, and a failed `check` becomes the refusal
    /// the form reports. Both yield `None`.
    pub(in crate::app) fn checked_setup<T>(
        &mut self,
        service: SetupService,
        check: impl FnOnce(&Self) -> Result<T, FormRefusal>,
    ) -> Option<T> {
        if self.setup_attempt(service).running() {
            return None;
        }
        check(self)
            .map_err(|refusal| self.setup_facts_mut(service).refusal = Some(refusal))
            .ok()
    }

    /// Start a Save on one Remote Service: capture the state to roll back to,
    /// move the generation on, hold the receiver, clear the refusal, and say
    /// the Save runs.
    pub(in crate::app) fn begin_setup_save<C, E>(
        &mut self,
        service: SetupService,
        slot: fn(&mut ServiceSetup) -> &mut SetupSlot<C, E>,
        rx: mpsc::Receiver<Result<C, E>>,
    ) {
        let previous_state = self.setup_gate(service).state();
        let generation = self.setup_gate(service).begin_setup();
        let target = slot(&mut self.setup);
        target.attempt = Some(RunningAttempt::Save {
            generation,
            previous_state,
            rx,
        });
        target.facts.refusal = None;
        self.flash(
            format!("Validating {} setup…", service.name()),
            ToastSeverity::Neutral,
        );
    }

    /// Start a Test on one Remote Service: hold the receiver, clear the
    /// refusal, and say the Test runs. A Test saves nothing and moves no gate.
    pub(in crate::app) fn begin_setup_test<C, E>(
        &mut self,
        service: SetupService,
        slot: fn(&mut ServiceSetup) -> &mut SetupSlot<C, E>,
        rx: mpsc::Receiver<Result<(), String>>,
    ) {
        let target = slot(&mut self.setup);
        target.attempt = Some(RunningAttempt::Test { rx });
        target.facts.refusal = None;
        self.flash(
            format!("Testing {} connection…", service.name()),
            ToastSeverity::Neutral,
        );
    }

    /// Settle a finished Save. A completion from a superseded attempt applies
    /// nothing. A failed Save rolls back through [`Self::fail_setup`]. A Save
    /// that still holds its generation runs `commit` with the candidate.
    pub(in crate::app) fn settle_setup<C, E: std::fmt::Display, R: Default>(
        &mut self,
        service: SetupService,
        completion: SetupCompletion<C, E>,
        commit: impl FnOnce(&mut Self, SetupGeneration, ServiceState, C) -> R,
    ) -> R {
        if !self.setup_gate(service).accepts(completion.generation) {
            tracing::debug!(
                name: "setup.completion.superseded",
                target: "shell",
                service = service.name(),
                "dropped a setup completion from a superseded attempt"
            );
            return R::default();
        }
        match completion.result {
            Ok(candidate) => commit(
                self,
                completion.generation,
                completion.previous_state,
                candidate,
            ),
            Err(error) => {
                self.fail_setup(
                    service,
                    completion.generation,
                    completion.previous_state,
                    error.to_string(),
                );
                R::default()
            }
        }
    }

    /// Roll one Remote Service back to the state its attempt started from and
    /// flash why. A stale attempt does nothing. A Snapcast rollback also
    /// re-adopts its still-running worker.
    pub(in crate::app) fn fail_setup(
        &mut self,
        service: SetupService,
        generation: SetupGeneration,
        previous_state: ServiceState,
        message: String,
    ) {
        if !self
            .setup_gate(service)
            .complete(generation, previous_state)
        {
            tracing::debug!(
                name: "setup.failure.superseded",
                target: "shell",
                service = service.name(),
                "dropped a setup failure from a superseded attempt"
            );
            return;
        }
        if service == SetupService::Snapcast {
            self.snapcast_runtime.readopt_worker();
        }
        self.flash(message, ToastSeverity::Warning);
    }

    /// Count one completed save and clear the refusal its form reported.
    pub(in crate::app) fn setup_saved(&mut self, service: SetupService) {
        let facts = self.setup_facts_mut(service);
        facts.saved += 1;
        facts.refusal = None;
    }

    /// Drain one Remote Service's attempt. The attempt leaves the slot first,
    /// so a stale or stopped attempt always frees the form. An attempt still
    /// running goes back and yields `None`. A Save hands its answer to `apply`.
    /// A Save or Test that stopped without answering fails or flashes its own
    /// message.
    pub(in crate::app) fn drain_setup<C, E, R: Default>(
        &mut self,
        service: SetupService,
        slot: fn(&mut ServiceSetup) -> &mut SetupSlot<C, E>,
        apply: fn(&mut Self, SetupCompletion<C, E>) -> R,
    ) -> Option<R> {
        let attempt = slot(&mut self.setup).attempt.take()?;
        match attempt {
            RunningAttempt::Save {
                generation,
                previous_state,
                rx,
            } => match rx.try_recv() {
                Ok(result) => Some(apply(
                    self,
                    SetupCompletion {
                        generation,
                        previous_state,
                        result,
                    },
                )),
                Err(TryRecvError::Empty) => {
                    slot(&mut self.setup).attempt = Some(RunningAttempt::Save {
                        generation,
                        previous_state,
                        rx,
                    });
                    None
                }
                Err(TryRecvError::Disconnected) => {
                    self.fail_setup(
                        service,
                        generation,
                        previous_state,
                        format!("{} setup stopped unexpectedly; retry", service.name()),
                    );
                    Some(R::default())
                }
            },
            RunningAttempt::Test { rx } => match rx.try_recv() {
                Ok(Ok(())) => {
                    self.flash(
                        format!("{} setup checks out", service.name()),
                        ToastSeverity::Success,
                    );
                    Some(R::default())
                }
                Ok(Err(message)) => {
                    self.flash(message, ToastSeverity::Warning);
                    Some(R::default())
                }
                Err(TryRecvError::Empty) => {
                    slot(&mut self.setup).attempt = Some(RunningAttempt::Test { rx });
                    None
                }
                Err(TryRecvError::Disconnected) => {
                    self.flash(
                        format!("{} test stopped unexpectedly; retry", service.name()),
                        ToastSeverity::Warning,
                    );
                    Some(R::default())
                }
            },
        }
    }
}
