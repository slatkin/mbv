//! Test-only in-memory HTTP transport for ureq.
//!
//! Replaces loopback `TcpListener` stubs: requests are recorded verbatim (the
//! same wire bytes ureq would put on a socket) and responses are served from a
//! script, so client code (headers, paths, bodies, failure classification) is
//! exercised without a real server, per the AGENTS.md mocks-only test policy.
//! A scripted response larger than the input buffer arrives over several reads,
//! as a socket delivers it, so a caller's body limit can be tested too.

use std::collections::VecDeque;
use std::io;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use ureq::config::Config;
use ureq::unversioned::resolver::DefaultResolver;
use ureq::unversioned::transport::{
    Buffers, ConnectionDetails, Connector, LazyBuffers, NextTimeout, Transport,
};
use ureq::{Agent, Error};

#[derive(Debug)]
enum Scripted {
    /// Raw HTTP response bytes.
    Respond(String),
    /// Respond after a delay, long past the caller's bound.
    Delayed(Duration, String),
    /// Fail the connection with the given io error kind.
    Fail(io::ErrorKind),
    /// Never respond within `hard_bound`; let the caller's bound time out.
    Stall(Duration),
}

#[derive(Debug)]
struct Shared {
    script: Mutex<VecDeque<Scripted>>,
    /// Answers keyed by a needle in the request's wire text, consulted for
    /// every request the needle matches and never consumed: a test with
    /// several concurrent fetch workers scripts each answer by its own
    /// request, so no worker depends on the others' arrival order.
    matched: Mutex<Vec<(String, String)>>,
    requests: Mutex<Vec<String>>,
    /// Signalled whenever a request is recorded, so a test can wait for the
    /// request instead of polling for it.
    requests_changed: Condvar,
}

/// Handle to the scripted responses and recorded requests of one mock agent.
#[derive(Clone, Debug)]
pub struct MockHttp {
    shared: Arc<Shared>,
}

impl Default for MockHttp {
    fn default() -> Self {
        Self::new()
    }
}

impl MockHttp {
    #[must_use]
    pub fn new() -> Self {
        Self {
            shared: Arc::new(Shared {
                script: Mutex::new(VecDeque::new()),
                matched: Mutex::new(Vec::new()),
                requests: Mutex::new(Vec::new()),
                requests_changed: Condvar::new(),
            }),
        }
    }

    /// Queue a response with the given status and JSON/text body.
    pub fn respond(&self, status: u16, body: &str) {
        self.push(Scripted::Respond(Self::response(status, body)));
    }

    /// Queue a redirect answer to `location`, the shape a server behind a
    /// reverse proxy sends when it moves a path: a status, an empty body, and
    /// the target as `Location`.
    pub fn respond_redirect(&self, status: u16, location: &str) {
        self.push(Scripted::Respond(format!(
            "HTTP/1.1 {status} Redirect\r\n\
             Location: {location}\r\n\
             Content-Length: 0\r\n\
             Connection: close\r\n\r\n"
        )));
    }

    /// Queue `count` responses with the given status and body: the scripted
    /// answer for the several requests that read one unchanging catalog in
    /// any interleaving, so the script covers whichever order they arrive in.
    pub fn respond_repeated(&self, status: u16, body: &str, count: usize) {
        for _ in 0..count {
            self.respond(status, body);
        }
    }

    /// Queue an answer for every request whose wire text contains `needle`,
    /// however many arrive and in whatever order, for the rest of the mock's
    /// life. A needle answer wins over the queued script.
    ///
    /// This is the script a test with concurrent fetch workers writes: a
    /// request's answer follows its own path, not its position in a
    /// sequence, so the workers' interleaving cannot change any answer.
    ///
    /// # Panics
    ///
    /// Panics if the `matched` mutex is poisoned: a previous holder panicked
    /// while holding the lock.
    pub fn respond_when(&self, needle: &str, status: u16, body: &str) {
        self.shared
            .matched
            .lock()
            .unwrap()
            .push((needle.to_string(), Self::response(status, body)));
    }

    fn response(status: u16, body: &str) -> String {
        let reason = if status == 200 { "OK" } else { "Error" };
        format!(
            "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
    }

    /// Queue a response that arrives only after `duration`, long after the
    /// caller's hard bound has fired (the abandoned worker still receives it).
    pub fn delayed(&self, duration: Duration, body: &str) {
        self.push(Scripted::Delayed(duration, Self::response(200, body)));
    }

    /// Queue a connection-level failure (refused / dropped / stalled socket).
    pub fn fail(&self, kind: io::ErrorKind) {
        self.push(Scripted::Fail(kind));
    }

    /// Queue a response that never arrives in time: the transport stalls past
    /// the caller's hard bound, which synthesizes the timed-out failure.
    pub fn stall(&self, duration: Duration) {
        self.push(Scripted::Stall(duration));
    }

    /// The full wire text of every request transmitted so far, in order.
    ///
    /// # Panics
    ///
    /// Panics if the `requests` mutex is poisoned: a previous holder panicked
    /// while holding the lock.
    #[must_use]
    pub fn requests(&self) -> Vec<String> {
        self.shared.requests.lock().unwrap().clone()
    }

    /// Number of requests transmitted so far, without cloning them.
    ///
    /// # Panics
    ///
    /// Panics if the `requests` mutex is poisoned: a previous holder panicked
    /// while holding the lock.
    #[must_use]
    pub fn request_count(&self) -> usize {
        self.shared.requests.lock().unwrap().len()
    }

    /// Blocks until at least `count` requests have been transmitted, or
    /// until `timeout` passes. Returns whether the count was reached.
    ///
    /// This waits for the outcome instead of polling for it: a test that
    /// needs a request to have been sent waits here rather than sleeping
    /// between checks.
    ///
    /// # Panics
    ///
    /// Panics if the `requests` mutex is poisoned: a previous holder panicked
    /// while holding the lock.
    #[must_use]
    pub fn wait_for_requests(&self, count: usize, timeout: Duration) -> bool {
        let requests = self.shared.requests.lock().unwrap();
        let (_requests, result) = self
            .shared
            .requests_changed
            .wait_timeout_while(requests, timeout, |requests| requests.len() < count)
            .unwrap();
        !result.timed_out()
    }

    /// Blocks until every needle of `needles` appears in a recorded request, or
    /// until `timeout` passes. Returns whether every needle was seen.
    ///
    /// A test with concurrent fetch workers waits for the requests it expects,
    /// not for a count of them: the workers' interleaving decides which request
    /// is the third, but not whether the ones the test names were sent.
    ///
    /// # Panics
    ///
    /// Panics if the `requests` mutex is poisoned: a previous holder panicked
    /// while holding the lock.
    #[must_use]
    pub fn wait_for_requests_containing(&self, needles: &[&str], timeout: Duration) -> bool {
        let requests = self.shared.requests.lock().unwrap();
        let (_requests, result) = self
            .shared
            .requests_changed
            .wait_timeout_while(requests, timeout, |requests| {
                !needles
                    .iter()
                    .all(|needle| requests.iter().any(|request| request.contains(needle)))
            })
            .unwrap();
        !result.timed_out()
    }

    fn push(&self, scripted: Scripted) {
        self.shared.script.lock().unwrap().push_back(scripted);
    }

    /// Build a ureq agent whose HTTP round-trips run entirely in memory.
    #[must_use]
    pub fn agent(&self) -> Agent {
        let connector = MockConnector {
            shared: Arc::clone(&self.shared),
        };
        Agent::with_parts(Config::default(), connector, DefaultResolver::default())
    }

    /// Like [`MockHttp::agent`], but built from the production
    /// [`agent_config`](crate::agent_config) for `service`, so tests exercise
    /// the real TLS/timeout/logging configuration.
    #[must_use]
    pub fn agent_for(&self, service: crate::HttpService) -> Agent {
        let connector = MockConnector {
            shared: Arc::clone(&self.shared),
        };
        Agent::with_parts(
            crate::agent_config(service, None, None),
            connector,
            DefaultResolver::default(),
        )
    }
}

impl Shared {
    /// The answer `request` gets: the first needle answer it matches, else
    /// the script's next entry, else a stall no caller waits out.
    fn next_response(&self, request: &str) -> Scripted {
        let matched = self
            .matched
            .lock()
            .unwrap()
            .iter()
            .find(|(needle, _)| request.contains(needle.as_str()))
            .map(|(_, raw)| raw.clone());
        if let Some(raw) = matched {
            return Scripted::Respond(raw);
        }
        self.script
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| Scripted::Stall(Duration::from_secs(3600)))
    }
}

#[derive(Debug)]
struct MockConnector {
    shared: Arc<Shared>,
}

impl<In: Transport> Connector<In> for MockConnector {
    type Out = MockTransport;

    fn connect(
        &self,
        _details: &ConnectionDetails,
        _chained: Option<In>,
    ) -> Result<Option<Self::Out>, Error> {
        Ok(Some(MockTransport {
            buffers: LazyBuffers::new(64 * 1024, 64 * 1024),
            shared: Arc::clone(&self.shared),
            received: String::new(),
            request_logged: false,
            response_served: false,
            pending: Vec::new(),
            delivered: 0,
        }))
    }
}

#[derive(Debug)]
struct MockTransport {
    buffers: LazyBuffers,
    shared: Arc<Shared>,
    /// Accumulated wire segments of the outgoing request.
    received: String,
    request_logged: bool,
    response_served: bool,
    /// The response bytes, and how many of them the input buffer has taken: a
    /// body larger than the buffer arrives over several `await_input` calls,
    /// exactly as a socket delivers it.
    pending: Vec<u8>,
    delivered: usize,
}

/// True once `wire` holds the full request: headers plus `Content-Length` body.
fn request_complete(wire: &str) -> bool {
    let Some(end) = wire.find("\r\n\r\n") else {
        return false;
    };
    let content_length = wire[..end]
        .lines()
        .find_map(|line| {
            line.to_ascii_lowercase()
                .strip_prefix("content-length: ")
                .and_then(|value| value.parse::<usize>().ok())
        })
        .unwrap_or(0);
    wire.len() >= end + 4 + content_length
}

impl Transport for MockTransport {
    fn buffers(&mut self) -> &mut dyn Buffers {
        &mut self.buffers
    }

    fn transmit_output(&mut self, amount: usize, _timeout: NextTimeout) -> Result<(), Error> {
        self.received
            .push_str(&String::from_utf8_lossy(&self.buffers.output()[..amount]));
        if !self.request_logged && request_complete(&self.received) {
            self.request_logged = true;
            self.shared
                .requests
                .lock()
                .unwrap()
                .push(self.received.clone());
            // A waiting test must learn that the request is now recorded.
            self.shared.requests_changed.notify_all();
        }
        Ok(())
    }

    fn await_input(&mut self, _timeout: NextTimeout) -> Result<bool, Error> {
        if self.delivered < self.pending.len() {
            return Ok(self.deliver_pending());
        }
        if self.response_served {
            // Connection: close — there is nothing after the response body.
            return Err(Error::Io(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "mock: closed",
            )));
        }
        match self.shared.next_response(&self.received) {
            Scripted::Respond(raw) => {
                self.start_response(raw);
                Ok(self.deliver_pending())
            }
            Scripted::Delayed(duration, raw) => {
                std::thread::sleep(duration);
                self.start_response(raw);
                Ok(self.deliver_pending())
            }
            Scripted::Fail(kind) => {
                self.response_served = true;
                Err(Error::Io(io::Error::new(kind, "mock: connection failed")))
            }
            Scripted::Stall(duration) => {
                self.response_served = true;
                std::thread::sleep(duration);
                Err(Error::Io(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "mock: no response",
                )))
            }
        }
    }

    fn is_open(&mut self) -> bool {
        !self.response_served
    }
}

impl MockTransport {
    /// Take `raw` as the response to deliver.
    fn start_response(&mut self, raw: String) {
        self.pending = raw.into_bytes();
        self.delivered = 0;
    }

    /// Copy as much of the pending response as the input buffer takes, and
    /// close the connection once all of it is delivered. Returns whether any
    /// byte was delivered.
    fn deliver_pending(&mut self) -> bool {
        let rest = &self.pending[self.delivered..];
        let count = {
            let input = self.buffers.input_append_buf();
            let count = rest.len().min(input.len());
            input[..count].copy_from_slice(&rest[..count]);
            count
        };
        self.buffers.input_appended(count);
        self.delivered += count;
        if self.delivered == self.pending.len() {
            self.response_served = true;
        }
        count > 0
    }
}
