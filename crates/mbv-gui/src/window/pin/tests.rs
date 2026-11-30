//! Tests of the panel host seam (design D3). The recording mock stands in for
//! the pinwin adapter, so the pin logic runs without a compositor.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use super::host::{Edge, Gutters, PanelError, PanelHost, PanelOptions, Reserve};

/// One control call as the mock received it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Call {
    Open(PanelOptions),
    SetGutters(Gutters),
}

#[derive(Default)]
struct MockState {
    calls: Vec<Call>,
    refusals: VecDeque<String>,
}

/// Records each control call and answers the scripted refusals in order. A
/// call with no refusal left succeeds. Clones share one state, so a test keeps
/// a handle after the clone goes into a `Box<dyn PanelHost>`.
#[derive(Clone, Default)]
struct RecordingHost {
    state: Rc<RefCell<MockState>>,
}

impl RecordingHost {
    /// Scripts the next control call to answer `Err(reason)`.
    fn refuse_next(&self, reason: &str) {
        self.state
            .borrow_mut()
            .refusals
            .push_back(reason.to_owned());
    }

    fn calls(&self) -> Vec<Call> {
        self.state.borrow().calls.clone()
    }

    fn answer(&self, call: Call) -> Result<(), PanelError> {
        let mut state = self.state.borrow_mut();
        state.calls.push(call);
        match state.refusals.pop_front() {
            Some(reason) => Err(PanelError::new(reason)),
            None => Ok(()),
        }
    }
}

impl PanelHost for RecordingHost {
    fn open_panel(&self, options: &PanelOptions) -> Result<(), PanelError> {
        self.answer(Call::Open(*options))
    }

    fn release_panel(&self) -> Result<(), PanelError> {
        Ok(())
    }

    fn set_size(
        &self,
        _px: u32,
        _reserve: Reserve,
        _tween_ms: Option<u32>,
    ) -> Result<(), PanelError> {
        Ok(())
    }

    fn set_edge(&self, _edge: Edge) -> Result<(), PanelError> {
        Ok(())
    }

    fn set_gutters(&self, gutters: Gutters) -> Result<(), PanelError> {
        self.answer(Call::SetGutters(gutters))
    }

    fn set_reserve(&self, _reserve: Reserve) -> Result<(), PanelError> {
        Ok(())
    }

    fn output_size(&self) -> Option<(u32, u32)> {
        None
    }
}

fn panel_options() -> PanelOptions {
    PanelOptions {
        edge: Edge::Right,
        size_px: 360,
        reserve: Reserve::Push,
        focus_ring: None,
        gutters: Gutters {
            top: 0,
            bottom: 0,
            left: 0,
            right: 0,
        },
        tween_ms: 200,
    }
}

#[test]
fn open_panel_reaches_the_host_through_the_trait_object() {
    let host = RecordingHost::default();
    let panel: Box<dyn PanelHost> = Box::new(host.clone());
    let options = panel_options();

    panel
        .open_panel(&options)
        .expect("the mock accepts an unscripted open");

    assert_eq!(host.calls(), [Call::Open(options)]);
}

#[test]
fn scripted_refusal_is_returned_once_and_each_call_is_recorded() {
    let host = RecordingHost::default();
    host.refuse_next("gutter outside the screen");
    let gutters = Gutters {
        top: 0,
        bottom: 0,
        left: -4,
        right: 0,
    };

    let refused = host.set_gutters(gutters);
    let accepted = host.set_gutters(gutters);

    assert_eq!(
        refused.unwrap_err().to_string(),
        "gutter outside the screen"
    );
    accepted.expect("the call after the scripted refusal is accepted");
    assert_eq!(
        host.calls(),
        [Call::SetGutters(gutters), Call::SetGutters(gutters)]
    );
}
