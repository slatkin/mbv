//! The window's input path into the core thread (design D3 of
//! `event-driven-core-mailbox`): one shared queue of [`CoreInput`] values,
//! and one wake in the App's mailbox. A push to an empty queue sends the
//! wake; a push to a non-empty queue sends none, because the core thread has
//! not yet taken the input that made the queue non-empty. The take side
//! empties the queue under the same lock the pushes use, so an input never
//! waits without a wake.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use mbv_client_core::AppEventSender;

use super::CoreInput;

/// The queue both ends share.
type Queue = Arc<Mutex<VecDeque<CoreInput>>>;

/// The window's end of the queue. It is cloned into each `CoreLink` and the
/// net provider.
#[derive(Clone, Debug)]
pub struct CoreInputSender {
    queue: Queue,
    wake: AppEventSender,
}

impl CoreInputSender {
    /// Queue `input`, waking the core thread when the queue was empty. The
    /// input comes back in the error when the wake fails because the App is
    /// gone, and the queue keeps nothing of it.
    pub fn send(&self, input: CoreInput) -> Result<(), CoreInput> {
        let mut queue = lock(&self.queue);
        push_waking(&mut queue, input, || self.wake.wake_client_input())
    }
}

/// The core thread's end of the queue. Dropping it clears the queue, so each
/// later push finds the queue empty, sends its wake, and reports the failed
/// wake when the App is gone (`event-driven-core-mailbox` design D3).
#[derive(Debug)]
pub struct CoreInputQueue {
    queue: Queue,
}

impl Drop for CoreInputQueue {
    fn drop(&mut self) {
        lock(&self.queue).clear();
    }
}

impl CoreInputQueue {
    /// Whether an input waits in the queue.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        lock(&self.queue).is_empty()
    }

    /// Take every queued input, in arrival order.
    #[must_use]
    pub fn take_all(&self) -> Vec<CoreInput> {
        lock(&self.queue).drain(..).collect()
    }

    /// Take the oldest queued input, if any.
    #[cfg(any(test, feature = "test"))]
    fn pop_front(&self) -> Option<CoreInput> {
        lock(&self.queue).pop_front()
    }
}

/// The window's sender and the core thread's queue, over the App's `wake`
/// sender. The App's mailbox is the wake's only route to the core thread.
#[must_use]
pub fn core_input_channel(wake: AppEventSender) -> (CoreInputSender, CoreInputQueue) {
    let queue: Queue = Arc::new(Mutex::new(VecDeque::new()));
    (
        CoreInputSender {
            queue: Arc::clone(&queue),
            wake,
        },
        CoreInputQueue { queue },
    )
}

/// Queue `input`, and send the wake first when the queue was empty. A failed
/// wake returns the input before anything is queued.
fn push_waking(
    queue: &mut VecDeque<CoreInput>,
    input: CoreInput,
    wake: impl FnOnce() -> bool,
) -> Result<(), CoreInput> {
    if queue.is_empty() && !wake() {
        return Err(input);
    }
    queue.push_back(input);
    Ok(())
}

/// The queue's lock, recovered from a poisoned lock: a poisoned queue must
/// never drop the window's inputs.
fn lock(queue: &Queue) -> MutexGuard<'_, VecDeque<CoreInput>> {
    queue.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The receiving end a test reads through, with the read methods the tests
/// used on the former channel. It keeps a stub `App` alive, because the
/// pushes wake that `App`'s mailbox: with the App dropped, every push would
/// fail.
#[cfg(any(test, feature = "test"))]
#[doc(hidden)]
pub struct TestInputReceiver {
    _app: mbv_client_core::App,
    queue: CoreInputQueue,
}

#[cfg(any(test, feature = "test"))]
impl std::fmt::Debug for TestInputReceiver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TestInputReceiver")
            .field("queue", &self.queue)
            .finish_non_exhaustive()
    }
}

/// A sender and a receiver over a stub `App` (see [`TestInputReceiver`]).
#[cfg(any(test, feature = "test"))]
#[doc(hidden)]
#[must_use]
pub fn test_input_channel() -> (CoreInputSender, TestInputReceiver) {
    let app = mbv_client_core::handoff_app();
    let (sender, queue) = core_input_channel(app.client_input_sender());
    (sender, TestInputReceiver { queue, _app: app })
}

#[cfg(any(test, feature = "test"))]
impl TestInputReceiver {
    /// The oldest queued input, or `Empty` when none waits.
    pub fn try_recv(&self) -> Result<CoreInput, std::sync::mpsc::TryRecvError> {
        self.queue
            .pop_front()
            .ok_or(std::sync::mpsc::TryRecvError::Empty)
    }

    /// Every queued input, oldest first, taking each as it is yielded.
    pub fn try_iter(&self) -> impl Iterator<Item = CoreInput> + '_ {
        std::iter::from_fn(|| self.queue.pop_front())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn push_sync(queue: &mut VecDeque<CoreInput>, wakes: &mut usize) {
        push_waking(queue, CoreInput::Sync, || {
            *wakes += 1;
            true
        })
        .expect("the wake succeeds");
    }

    #[test]
    fn several_pushes_before_a_read_send_one_wake_and_a_later_push_another() {
        let mut queue = VecDeque::new();
        let mut wakes = 0;
        push_sync(&mut queue, &mut wakes);
        push_sync(&mut queue, &mut wakes);
        push_sync(&mut queue, &mut wakes);
        assert_eq!(wakes, 1);

        // The core thread's read empties the queue.
        queue.clear();
        push_sync(&mut queue, &mut wakes);
        assert_eq!(wakes, 2);
    }
}
