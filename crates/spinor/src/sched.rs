//! The scheduler: one M with one P, in Go's terms.
//!
//! The scheduler loop runs on the thread's own stack, like Go's `g0`. A
//! spin never switches straight to another spin. It switches to the
//! scheduler with a reason (yield, park or exit), and the scheduler acts on
//! that reason on its own stack, as Go's `gosched_m`, `park_m` and
//! `goexit0` do, then switches into the next spin.
//!
//! Aliasing: the runtime is reached through a raw pointer. No `&mut
//! Runtime` is kept alive across a stack switch, because the code on the
//! other side of the switch uses the runtime too.

use std::any::Any;
use std::cell::Cell;
use std::fmt;
use std::io;
use std::panic::{self, AssertUnwindSafe};
use std::ptr;
use std::time::{Duration, Instant};

use crate::arch;
use crate::runq::RunQueue;
use crate::stack::{Stack, StackPool};
use crate::timers::Timers;

/// Runtime settings.
#[derive(Debug, Clone)]
pub struct Config {
    stack_size: usize,
    time_slice: Duration,
    max_free_stacks: usize,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            stack_size: 256 * 1024,
            time_slice: Duration::from_millis(10),
            max_free_stacks: 1024,
        }
    }
}

impl Config {
    /// Usable bytes per spin stack (default 256 KiB). The OS only backs the
    /// pages a spin touches, so a large value costs little memory.
    pub fn stack_size(mut self, bytes: usize) -> Self {
        self.stack_size = bytes;
        self
    }

    /// How long a spin may run before [`maybe_yield`] yields (default
    /// 10 ms, Go's `forcePreemptNS`).
    pub fn time_slice(mut self, slice: Duration) -> Self {
        self.time_slice = slice;
        self
    }

    /// How many finished stacks to keep for reuse (default 1024).
    pub fn max_free_stacks(mut self, count: usize) -> Self {
        self.max_free_stacks = count;
        self
    }
}

/// Identifies a spin. Ids start at 1 (the main spin) and are never reused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SpinId(u64);

impl SpinId {
    pub fn as_u64(self) -> u64 {
        self.0
    }
}

impl fmt::Display for SpinId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "spin {}", self.0)
    }
}

/// Why [`run`] could not finish.
#[derive(Debug)]
pub enum RunError {
    /// Spins are alive, but none can run and no timer will wake one.
    Deadlock { blocked: usize },
    /// `run` was called from inside a running spin or runtime.
    Nested,
    /// A stack could not be mapped.
    Stack(io::Error),
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RunError::Deadlock { blocked } => {
                write!(f, "all spins are asleep - deadlock! ({blocked} blocked)")
            }
            RunError::Nested => f.write_str("spinor::run called inside a running runtime"),
            RunError::Stack(err) => write!(f, "cannot map a spin stack: {err}"),
        }
    }
}

impl std::error::Error for RunError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            RunError::Stack(err) => Some(err),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Runnable,
    Running,
    Waiting,
}

/// Why a spin switched back to the scheduler.
#[derive(Debug, Clone, Copy)]
enum Stop {
    Yield,
    Park,
    Exit,
}

struct Spin {
    id: SpinId,
    /// Saved stack pointer while the spin is not running (Go's `g.sched`).
    sp: usize,
    /// Lowest usable address of the stack (Go's `stack.lo`).
    stack_lo: usize,
    stack: Option<Stack>,
    entry: Option<Box<dyn FnOnce()>>,
    state: State,
}

struct Runtime {
    config: Config,
    slots: Vec<Option<Spin>>,
    free_slots: Vec<usize>,
    runq: RunQueue<usize>,
    timers: Timers<usize>,
    pool: StackPool,
    /// The scheduler's saved stack pointer while a spin runs (Go's `g0.sched`).
    sched_sp: usize,
    current: Option<usize>,
    stop: Option<Stop>,
    live: usize,
    next_id: u64,
    panic: Option<Box<dyn Any + Send>>,
    slice_start: Instant,
    ticks: u32,
}

thread_local! {
    static CURRENT: Cell<*mut Runtime> = const { Cell::new(ptr::null_mut()) };
}

fn runtime_ptr() -> *mut Runtime {
    CURRENT.with(|c| c.get())
}

/// Clears the thread's runtime pointer, even when `run` unwinds.
struct ResetCurrent;

impl Drop for ResetCurrent {
    fn drop(&mut self) {
        CURRENT.with(|c| c.set(ptr::null_mut()));
    }
}

impl Runtime {
    fn new(config: Config) -> Runtime {
        Runtime {
            pool: StackPool::new(config.stack_size, config.max_free_stacks),
            config,
            slots: Vec::new(),
            free_slots: Vec::new(),
            runq: RunQueue::new(),
            timers: Timers::new(),
            sched_sp: 0,
            current: None,
            stop: None,
            live: 0,
            next_id: 1,
            panic: None,
            slice_start: Instant::now(),
            ticks: 0,
        }
    }

    fn spin_mut(&mut self, slot: usize) -> &mut Spin {
        self.slots[slot]
            .as_mut()
            .expect("spinor: no spin in this slot")
    }
}

/// Create a spin and put it in `runnext` (Go's `newproc` + `runqput(.., true)`).
///
/// # Safety
///
/// `rt` must be the live runtime of this thread.
unsafe fn new_spin(rt: *mut Runtime, entry: Box<dyn FnOnce()>) -> io::Result<SpinId> {
    let r = unsafe { &mut *rt };
    let stack = r.pool.take()?;
    // SAFETY: `stack.top()` ends a writable mapping much larger than 64 bytes.
    let sp = unsafe { arch::init_stack(stack.top(), spin_entry, rt as usize) };
    let id = SpinId(r.next_id);
    r.next_id += 1;
    let stack_lo = stack.top() - stack.usable();
    let spin = Spin {
        id,
        sp,
        stack_lo,
        stack: Some(stack),
        entry: Some(entry),
        state: State::Runnable,
    };
    let slot = match r.free_slots.pop() {
        Some(slot) => {
            r.slots[slot] = Some(spin);
            slot
        }
        None => {
            r.slots.push(Some(spin));
            r.slots.len() - 1
        }
    };
    r.live += 1;
    r.runq.push_next(slot);
    Ok(id)
}

/// The first Rust code on a new spin's stack, called by the trampoline.
unsafe extern "C" fn spin_entry(rt: usize) -> ! {
    let rt = rt as *mut Runtime;
    let entry = {
        let r = unsafe { &mut *rt };
        let slot = r
            .current
            .expect("spinor: spin started without a current slot");
        r.spin_mut(slot)
            .entry
            .take()
            .expect("spinor: spin started twice")
    };
    // A panic must never unwind into the assembly below us. Catch it here
    // and raise it again on the scheduler's stack.
    if let Err(payload) = panic::catch_unwind(AssertUnwindSafe(entry)) {
        unsafe { (*rt).panic = Some(payload) };
    }
    unsafe { switch_to_scheduler(rt, Stop::Exit) };
    // The scheduler never resumes an exited spin.
    std::process::abort();
}

/// Leave the current spin (Go's `mcall`). Returns when the spin is resumed.
///
/// # Safety
///
/// Must be called on a spin's stack, with `rt` the live runtime.
unsafe fn switch_to_scheduler(rt: *mut Runtime, why: Stop) {
    let (save, load) = {
        let r = unsafe { &mut *rt };
        r.stop = Some(why);
        let slot = r.current.expect("spinor: not inside a spin");
        let save: *mut usize = &mut r.spin_mut(slot).sp;
        (save, r.sched_sp)
    };
    // SAFETY: `save` points into the slot table, which nobody touches until
    // the switch has written it. `load` is the scheduler's saved stack.
    unsafe { arch::switch(save, load) };
}

/// The scheduler loop (Go's `schedule` + `findRunnable` + `execute`).
///
/// # Safety
///
/// Must run on the thread's own stack, with `rt` the live runtime.
unsafe fn schedule(rt: *mut Runtime) -> Result<(), RunError> {
    loop {
        // Find a runnable spin, sleeping for timers if needed.
        let slot = {
            let r = unsafe { &mut *rt };
            let mut found = None;
            while found.is_none() {
                for slot in r.timers.pop_due(Instant::now()) {
                    ready_slot(r, slot);
                }
                found = r.runq.pop();
                if found.is_none() {
                    if r.live == 0 {
                        return Ok(());
                    }
                    match r.timers.next_deadline() {
                        Some(deadline) => {
                            std::thread::sleep(deadline.saturating_duration_since(Instant::now()))
                        }
                        None => return Err(RunError::Deadlock { blocked: r.live }),
                    }
                }
            }
            found.unwrap_or_default()
        };

        // Run it until it stops (Go's `execute` + `gogo`).
        let (save, load) = {
            let r = unsafe { &mut *rt };
            r.current = Some(slot);
            r.slice_start = Instant::now();
            let spin = r.spin_mut(slot);
            spin.state = State::Running;
            let load = spin.sp;
            let save: *mut usize = &mut r.sched_sp;
            (save, load)
        };
        // SAFETY: `load` was saved by `switch` or built by `init_stack`, and
        // the spin's stack is still mapped.
        unsafe { arch::switch(save, load) };

        // Back on the scheduler stack: act on why the spin stopped.
        let r = unsafe { &mut *rt };
        let slot = r.current.take().expect("spinor: lost the current spin");
        match r
            .stop
            .take()
            .expect("spinor: spin stopped without a reason")
        {
            Stop::Yield => {
                r.spin_mut(slot).state = State::Runnable;
                r.runq.push_back(slot);
            }
            Stop::Park => r.spin_mut(slot).state = State::Waiting,
            Stop::Exit => {
                // Go's `goexit0`: free the stack from outside it.
                let mut spin = r.slots[slot].take().expect("spinor: exit of an empty slot");
                if let Some(stack) = spin.stack.take() {
                    r.pool.give(stack);
                }
                r.free_slots.push(slot);
                r.live -= 1;
            }
        }
        if let Some(payload) = r.panic.take() {
            panic::resume_unwind(payload);
        }
    }
}

fn ready_slot(r: &mut Runtime, slot: usize) {
    let spin = r.spin_mut(slot);
    assert_eq!(
        spin.state,
        State::Waiting,
        "spinor: ready on a spin that is not waiting"
    );
    spin.state = State::Runnable;
    r.runq.push_next(slot);
}

/// The slot of the running spin, if called from a spin.
pub(crate) fn current_slot() -> Option<usize> {
    let rt = runtime_ptr();
    if rt.is_null() {
        None
    } else {
        unsafe { (*rt).current }
    }
}

/// Park the current spin until [`ready`] is called for it (Go's `gopark`).
pub(crate) fn park() {
    let rt = runtime_ptr();
    assert!(
        !rt.is_null() && current_slot().is_some(),
        "spinor: park outside a spin"
    );
    unsafe { switch_to_scheduler(rt, Stop::Park) };
}

/// Make a parked spin runnable; it runs next (Go's `goready`).
pub(crate) fn ready(slot: usize) {
    let rt = runtime_ptr();
    assert!(!rt.is_null(), "spinor: ready outside a runtime");
    ready_slot(unsafe { &mut *rt }, slot);
}

/// Run `main` as the first spin with the default [`Config`], and return
/// when every spin has finished.
///
/// Unlike Go, the program does not stop when `main` returns: `run` waits
/// for all spins. A panic in any spin stops the runtime and continues
/// unwinding out of `run`.
pub fn run<F: FnOnce() + 'static>(main: F) -> Result<(), RunError> {
    run_with(Config::default(), main)
}

/// [`run`] with explicit settings.
pub fn run_with<F: FnOnce() + 'static>(config: Config, main: F) -> Result<(), RunError> {
    if !runtime_ptr().is_null() {
        return Err(RunError::Nested);
    }
    let mut runtime = Box::new(Runtime::new(config));
    let rt: *mut Runtime = &mut *runtime;
    CURRENT.with(|c| c.set(rt));
    let _reset = ResetCurrent;
    unsafe { new_spin(rt, Box::new(main)) }.map_err(RunError::Stack)?;
    let result = unsafe { schedule(rt) };
    // Spins still parked (after a deadlock) never finish. Their stacks are
    // unmapped; values living on those stacks are leaked, not dropped.
    drop(runtime);
    result
}

/// Start `f` as a new spin and return its id. Like Go's `go f()`, the new
/// spin runs later, when the current one stops.
///
/// # Panics
///
/// Outside [`run`], or if no stack can be mapped.
pub fn spin<F: FnOnce() + 'static>(f: F) -> SpinId {
    let rt = runtime_ptr();
    assert!(!rt.is_null(), "spinor::spin called outside spinor::run");
    match unsafe { new_spin(rt, Box::new(f)) } {
        Ok(id) => id,
        Err(err) => panic!("spinor: cannot map a spin stack: {err}"),
    }
}

/// Give other spins a turn (Go's `runtime.Gosched`). Outside a spin it does
/// nothing.
pub fn yield_now() {
    let rt = runtime_ptr();
    if !rt.is_null() && current_slot().is_some() {
        unsafe { switch_to_scheduler(rt, Stop::Yield) };
    }
}

/// Yield only if the current spin has used up its time slice. Cheap enough
/// to call in every loop iteration: it reads the clock every 64 calls.
/// This is spinor's stand-in for Go's preemption check.
pub fn maybe_yield() {
    let rt = runtime_ptr();
    if rt.is_null() || current_slot().is_none() {
        return;
    }
    let due = {
        let r = unsafe { &mut *rt };
        r.ticks = r.ticks.wrapping_add(1);
        r.ticks % 64 == 0 && r.slice_start.elapsed() >= r.config.time_slice
    };
    if due {
        yield_now();
    }
}

/// Park the current spin for at least `duration`. Outside a spin it sleeps
/// the thread.
pub fn sleep(duration: Duration) {
    let rt = runtime_ptr();
    let Some(slot) = current_slot() else {
        std::thread::sleep(duration);
        return;
    };
    if duration.is_zero() {
        yield_now();
        return;
    }
    unsafe { (*rt).timers.add(Instant::now() + duration, slot) };
    park();
}

/// Bytes left on the current spin's stack, or `None` outside a spin.
///
/// Rust cannot grow a spin's stack, so code that recurses deeply (like an
/// interpreter) can check this and fail cleanly before it reaches the
/// guard page. It plays the role of Go's `stackguard0` check.
#[inline(never)]
pub fn stack_remaining() -> Option<usize> {
    let rt = runtime_ptr();
    let slot = current_slot()?;
    let marker = 0u8;
    let here = std::hint::black_box(&marker) as *const u8 as usize;
    let r = unsafe { &*rt };
    let lo = r.slots[slot].as_ref()?.stack_lo;
    Some(here.saturating_sub(lo))
}

/// The id of the running spin, or `None` outside a spin.
pub fn current() -> Option<SpinId> {
    let rt = runtime_ptr();
    let slot = current_slot()?;
    let r = unsafe { &*rt };
    r.slots[slot].as_ref().map(|s| s.id)
}

/// Number of spins that have started and not finished, including the
/// current one. Zero outside [`run`].
pub fn live_spins() -> usize {
    let rt = runtime_ptr();
    if rt.is_null() {
        0
    } else {
        unsafe { (*rt).live }
    }
}
