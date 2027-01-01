//! The one setup lifecycle every Remote Service's Save and Test run through
//! (change `collapse-service-setup-lifecycle`, design D1–D5): the attempt a
//! slot holds, the refusal and saved count its form reports, and the toast each
//! outcome raises. A Service's own completion arm supplies only its commit.

use crate::app::App;
use crate::app::dispatch::notify::ToastSeverity;
use crate::app::state::service_runtime::AttemptGate;
use crate::app::state::service_setup::{
    CompletionGuard, RunningAttempt, SaveTake, ServiceSetup, ServiceSetupEvent, SetupAttempt,
    SetupCompletion, SetupFacts, SetupService, SetupSlot, SetupStatus, SetupTestGuard,
    WorkerAnswer, take_answer_with_token,
};
use crate::forms::FormRefusal;
use mbv_core::service_runtime::{ServiceState, SetupGeneration};

/// The attempt a slot holds, as a Client reads it.
fn attempt_of(slot: &SetupSlot) -> SetupAttempt {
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
    /// move the generation on, issue the token its answer carries, clear the
    /// refusal, and say the Save runs. The guard the worker answers through is
    /// returned for the caller to hand to that worker.
    pub(in crate::app) fn begin_setup_save<C, E>(
        &mut self,
        service: SetupService,
        slot: fn(&mut ServiceSetup) -> &mut SetupSlot,
        wrap: impl FnOnce(u64, Box<WorkerAnswer<Result<C, E>>>) -> ServiceSetupEvent + Send + 'static,
    ) -> CompletionGuard<Result<C, E>> {
        let previous_state = self.setup_gate(service).state();
        let generation = self.setup_gate(service).begin_setup();
        let (token, guard) = CompletionGuard::issue_token(self.inbox.sender(), wrap);
        let target = slot(&mut self.setup);
        target.attempt = Some(RunningAttempt::Save {
            generation,
            previous_state,
            token,
        });
        target.facts.refusal = None;
        self.flash(
            format!("Validating {} setup…", service.name()),
            ToastSeverity::Neutral,
        );
        guard
    }

    /// Start a Test on one Remote Service: issue the token its answer carries,
    /// clear the refusal, and say the Test runs. A Test saves nothing and moves
    /// no gate. The guard the worker answers through is returned for the caller
    /// to hand to that worker.
    pub(in crate::app) fn begin_setup_test(
        &mut self,
        service: SetupService,
        slot: fn(&mut ServiceSetup) -> &mut SetupSlot,
    ) -> SetupTestGuard {
        let (token, guard) =
            CompletionGuard::issue_token(self.inbox.sender(), move |token, answer| {
                ServiceSetupEvent::SetupTest(service, token, answer)
            });
        let target = slot(&mut self.setup);
        target.attempt = Some(RunningAttempt::Test { token });
        target.facts.refusal = None;
        self.flash(
            format!("Testing {} connection…", service.name()),
            ToastSeverity::Neutral,
        );
        guard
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

    /// Drain one Remote Service's attempt. Both kinds of this Service are read
    /// on every drain. The answer of the running attempt's kind, if it has
    /// landed, frees the slot first, so a stopped attempt always frees the form.
    /// A Save hands its answer to `apply`. A Save or Test that stopped without
    /// answering fails or flashes its own message. An attempt whose answer has
    /// not landed stays in its slot and yields `None`. Every answer of the other
    /// kind, and every answer under another token, is stale and is discarded.
    pub(in crate::app) fn drain_setup<C, E, R: Default>(
        &mut self,
        service: SetupService,
        slot: fn(&mut ServiceSetup) -> &mut SetupSlot,
        take_save: SaveTake<C, E>,
        apply: fn(&mut Self, SetupCompletion<C, E>) -> R,
    ) -> Option<R> {
        let (save_token, test_token) = match slot(&mut self.setup).attempt.as_ref() {
            Some(RunningAttempt::Save { token, .. }) => (Some(*token), None),
            Some(RunningAttempt::Test { token }) => (None, Some(*token)),
            None => (None, None),
        };
        let save = take_answer_with_token(save_token, || take_save(&mut self.inbox));
        let test = take_answer_with_token(test_token, || self.inbox.next_setup_test(service));
        match (slot(&mut self.setup).attempt.take(), save, test) {
            (
                Some(RunningAttempt::Save {
                    generation,
                    previous_state,
                    ..
                }),
                Some(answer),
                _,
            ) => Some(match answer {
                WorkerAnswer::Answered(result) => apply(
                    self,
                    SetupCompletion {
                        generation,
                        previous_state,
                        result,
                    },
                ),
                WorkerAnswer::Stopped => {
                    self.fail_setup(
                        service,
                        generation,
                        previous_state,
                        format!("{} setup stopped unexpectedly; retry", service.name()),
                    );
                    R::default()
                }
            }),
            (Some(RunningAttempt::Test { .. }), _, Some(answer)) => {
                match answer {
                    WorkerAnswer::Answered(Ok(())) => self.flash(
                        format!("{} setup checks out", service.name()),
                        ToastSeverity::Success,
                    ),
                    WorkerAnswer::Answered(Err(message)) => {
                        self.flash(message, ToastSeverity::Warning);
                    }
                    WorkerAnswer::Stopped => self.flash(
                        format!("{} test stopped unexpectedly; retry", service.name()),
                        ToastSeverity::Warning,
                    ),
                }
                Some(R::default())
            }
            (attempt, _, _) => {
                slot(&mut self.setup).attempt = attempt;
                None
            }
        }
    }
}
