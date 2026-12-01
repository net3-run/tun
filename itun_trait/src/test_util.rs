//! Runtime helpers shared by every crate's integration tests.
//!
//! Ships behind the `test-util` feature so release builds carry none of it.

use core::{
  future::Future,
  pin::pin,
  task::{Context, Poll, Waker},
};

/// Poll turns one no-op-waker drive may spend before the test fails.
///
/// The no-op waker never fires, so a future that is still pending after this
/// many turns can only make progress through its own immediate re-polls; a
/// genuinely blocked future means the drive is broken and the test must fail
/// instead of hang.
const POLL_MAX: u32 = 1024;

/// Polls `fut` to completion with a no-op waker.
///
/// Test drives always keep the driving source ready, so the code under test
/// never reaches its real watcher await and re-polling in place is enough.
pub fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  for _ in 0..POLL_MAX {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
  panic!("future still pending after {POLL_MAX} no-op polls");
}
