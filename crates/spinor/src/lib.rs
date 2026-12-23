//! spinor: Go-style goroutines ("spins") for Rust, on a pool of worker
//! threads.
//!
//! Each spin has its own stack. Switching between spins is a few lines of
//! assembly that save six registers and swap the stack pointer, modelled on
//! Go's `mcall` and `gogo`. Each worker thread runs a scheduler loop on its
//! own stack, like Go's `g0`, with a local run queue, a `runnext` slot and
//! work stealing, like Go's Ms and Ps.
//!
//! ```
//! use std::time::Duration;
//!
//! spinor::run(|| {
//!     let ch = spinor::Chan::new(0); // unbuffered
//!     let tx = ch.clone();
//!     spinor::spin(move || {
//!         spinor::sleep(Duration::from_millis(1));
//!         tx.send(42).unwrap();
//!     });
//!     assert_eq!(ch.recv(), Some(42));
//! })
//! .unwrap();
//! ```
//!
//! Scope of this version: x86-64 and ARM64 on Unix, cooperative scheduling (spins stop
//! at [`yield_now`], [`sleep`], channel operations and [`maybe_yield`]),
//! fixed-size stacks with a guard page, and channels without `select`.
//! [`Config::workers`] sets the number of threads; `workers(1)` gives a
//! fixed, repeatable order.
//!
//! Blocking work (sockets, pipes) goes to [`run_outside`], which runs it on
//! its own thread while the spin waits. [`outside_work`] tells the deadlock
//! check that such work is pending.
//!
//! With the optional Cargo feature `pause`, `pause_all` holds every other
//! spin still and lists the spins, channels and run queues as data (see the
//! `pause_all` docs). It is off by default; without it, nothing is compiled.

mod arch;
mod chan;
mod runq;
mod sched;
mod stack;
mod timers;

pub use chan::{Chan, CloseError, SendError};
#[cfg(feature = "pause")]
pub use sched::pause::{
    ChanId, ChanInfo, ChanView, PauseError, Paused, RunQueueInfo, SpinInfo, SpinState, pause_all,
};
pub use sched::{
    Config, OutsideWork, RunError, SpinId, current, live_spins, maybe_yield, outside_work, run,
    run_outside, run_with, sleep, spin, stack_remaining, workers, yield_now,
};
