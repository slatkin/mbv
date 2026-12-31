//! The Subsonic Service's test seams (change `add-subsonic-service`, task
//! 8.3): the answers a setup Save, a setup Test, and the post-Ready Music
//! folder load receive, so a Client's test drives the submit, the commit, the
//! refusal, and the Test line without opening a connection. The seams sit in
//! their own child module so `test_reads.rs` stays within its line ceiling, as
//! the Audiobookshelf seeds do.

use mbv_subsonic::{SubsonicAuth, SubsonicClient, SubsonicError};

use super::super::App;
use crate::app::dispatch::session::service_startup::{
    SubsonicSetupCompletion, SubsonicSetupRequest, SubsonicStartupCompletion,
    SubsonicValidatedCandidate, SubsonicWorkerStep,
};
use crate::app::state::service_setup::Worker;

/// What the next Subsonic setup Save answers: the candidate a server that
/// accepts the typed values yields, or the failure a refusing one reports.
#[derive(Clone, Debug)]
enum SetupAnswer {
    Accept,
    Reject(SubsonicError),
}

impl SetupAnswer {
    /// The completion result for the values the submit hands the seam.
    fn result(
        &self,
        server_url: &str,
        username: &str,
        password: &str,
        levels: Vec<String>,
    ) -> Result<SubsonicValidatedCandidate, SubsonicError> {
        match self {
            Self::Accept => SubsonicClient::new(
                server_url,
                username,
                &SubsonicAuth::Password(password.to_owned()),
            )
            .map(|client| SubsonicValidatedCandidate {
                setup: mbv_config::SubsonicSetup::new(server_url, username),
                password: password.to_owned(),
                client,
                levels,
            }),
            Self::Reject(failure) => Err(failure.clone()),
        }
    }
}

impl App {
    /// Set the Owner's Subsonic queue admission (task 9.4 of
    /// `add-subsonic-service`): the play and enqueue arms submit a Subsonic item
    /// only to an Owner that advertises `subsonic-queue`, and a Client's test
    /// has no live Owner. The stub owner's ctrl compatibility carries the gate,
    /// so the player proxy is rebuilt over a stub remote with the requested
    /// capability, and the commands the stub Owner receives come back as the
    /// receiver a test reads.
    #[cfg(any(test, feature = "test"))]
    pub fn set_subsonic_admission_for_test(
        &mut self,
        admitted: bool,
    ) -> std::sync::mpsc::Receiver<mbv_ctrl::CtrlCmd> {
        let (mut remote, player_rx, command_rx) =
            mbv_remote_player::RemotePlayer::stub_with_command_rx(Vec::new(), 0);
        let mut compatibility = mbv_ctrl::CtrlCompatibility::current();
        compatibility.set(mbv_ctrl::CTRL_CAP_SUBSONIC_QUEUE, admitted);
        remote.set_ctrl_compatibility_for_test(compatibility);
        let always_play_next = self.player.always_play_next;
        self.player = mbv_player::PlayerProxy::from_remote(remote, always_play_next);
        self.player_rx = player_rx;
        // The construction's own preference sync lands on the channel before
        // the caller starts, as `stub_app_with_queue_and_cmd_rx` drains it.
        while command_rx.try_recv().is_ok() {}
        command_rx
    }

    /// Install a Ready Subsonic runtime that lists `folders` and holds
    /// `client` (task 9.6 of `add-subsonic-service`): a Client's test drives
    /// the Subsonic Music destinations with no request leaving the process,
    /// over the mock transport the caller built the client with.
    #[cfg(any(test, feature = "test"))]
    pub fn install_subsonic_music_for_test(
        &mut self,
        folders: Vec<mbv_subsonic::MusicFolder>,
        client: SubsonicClient,
    ) {
        self.subsonic_runtime.gate.state = mbv_core::service_runtime::ServiceState::Ready;
        self.subsonic_runtime.gate.committed = Some(client);
        self.subsonic_runtime.folders = folders;
    }

    /// Answer the next Subsonic setup Save as a server that accepts the typed
    /// values does: the validation seam builds the candidate, and the submit,
    /// the drain, and the commit run as production runs them, with no request
    /// sent.
    #[cfg(any(test, feature = "test"))]
    pub fn accept_subsonic_setup_for_test(&mut self) {
        self.answer_subsonic_setup_for_test(SetupAnswer::Accept);
    }

    /// Answer the next Subsonic setup Save with the refusal a server that
    /// rejects the credential reports: nothing is committed, and the form says
    /// why.
    #[cfg(any(test, feature = "test"))]
    pub fn reject_subsonic_setup_for_test(&mut self) {
        self.answer_subsonic_setup_for_test(SetupAnswer::Reject(SubsonicError::CredentialRejected));
    }

    /// Answer the next Subsonic setup Test with `result`, as its worker does:
    /// the form reports the outcome and nothing is saved.
    #[cfg(any(test, feature = "test"))]
    pub fn answer_subsonic_setup_test_for_test(&mut self, result: Result<(), SubsonicError>) {
        self.subsonic_setup_test = Box::new(move |_server_url, _username, _password| {
            let (tx, rx) = std::sync::mpsc::channel();
            let _ = tx.send(
                crate::app::dispatch::session::service_startup::SubsonicSetupTestCompletion {
                    result: result.clone(),
                },
            );
            rx
        });
    }

    /// Answer the next Subsonic Music folder load with `folders`, as the worker
    /// of a server that lists them does (design D1): every path that reaches
    /// Ready lists the committed setup's folders after its commit, so a
    /// committing test answers them at once instead of leaving the drain and a
    /// real worker's failure to a race.
    #[cfg(any(test, feature = "test"))]
    pub fn answer_subsonic_folder_load_for_test(
        &mut self,
        folders: Vec<mbv_subsonic::MusicFolder>,
    ) {
        self.subsonic_folder_load = Box::new(move |_config, generation| {
            let (tx, rx) = std::sync::mpsc::channel();
            let _ = tx.send(SubsonicStartupCompletion {
                generation,
                result: Ok(SubsonicWorkerStep::Listed(folders.clone())),
            });
            Worker { generation, rx }
        });
    }

    /// Install the validation seam over `answer`: the closure answers the
    /// attempt's request, as the worker does.
    #[cfg(any(test, feature = "test"))]
    fn answer_subsonic_setup_for_test(&mut self, answer: SetupAnswer) {
        self.subsonic_setup_validation = Box::new(move |request: SubsonicSetupRequest| {
            let (tx, rx) = std::sync::mpsc::channel();
            let _ = tx.send(SubsonicSetupCompletion {
                generation: request.generation,
                previous_state: request.previous_state,
                result: answer.result(
                    &request.server_url,
                    &request.username,
                    &request.password,
                    request.levels,
                ),
            });
            rx
        });
    }
}
