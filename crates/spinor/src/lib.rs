//! spinor: Go-style goroutines ("spins") for Rust, on one thread.
//!
//! Each spin has its own stack. Switching between spins is a few lines of
//! assembly that save six registers and swap the stack pointer, modelled on
//! Go's `mcall` and `gogo`. The scheduler loop runs on the thread's own
//! stack, like Go's `g0`, with a run queue and a `runnext` slot.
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
//! Scope of this version: one thread, cooperative scheduling (spins stop at
//! [`yield_now`], [`sleep`], channel operations and [`maybe_yield`]),
//! fixed-size stacks with a guard page, and channels without `select`.

mod arch;
mod chan;
mod runq;
mod sched;
mod stack;
mod timers;

pub use chan::{Chan, CloseError, SendError};
pub use sched::{
    Config, RunError, SpinId, current, live_spins, maybe_yield, run, run_with, sleep, spin,
    stack_remaining, workers, yield_now,
};
