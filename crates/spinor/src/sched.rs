//! The scheduler: Go's M:N model with worker threads.
//!
//! - Each **worker** is one OS thread (Go's M) that owns one local run
//!   queue (Go's P). `Config::workers` sets how many there are (Go's
//!   `GOMAXPROCS`). With one worker the order of execution is fully
//!   deterministic, which the tests use.
//! - A worker's scheduler loop runs on the thread's own stack, like Go's
//!   `g0`. A spin never switches straight to another spin. It switches to
//!   its worker's scheduler with a reason (yield, park or exit), and the
//!   scheduler acts on that reason on its own stack, as Go's `gosched_m`,
//!   `park_m` and `goexit0` do, then switches into the next spin.
//! - A worker looks for work like Go's `findRunnable`: due timers, the
//!   global queue every 61st round, its local queue (with a `runnext`
//!   slot), a batch from the global queue, then it steals half of another
//!   worker's queue. With nothing to do it sleeps on a condition variable.
//!
//! Parking across threads: a spin that waits (on a channel or a timer)
//! first marks itself `PARKING` while it still holds the lock that guards
//! the wait, then releases that lock, then switches away. A waker that
//! finds it `PARKING` only marks it `NOTIFIED`; the worker that finishes
//! the switch sees that and requeues it. This replaces Go's trick of
//! releasing the lock on `g0` (`park_m` calls `unlockf`), and it means a
//! spin can never be resumed on two threads at once.
//!
//! Spins move between threads. Code inside a spin must not keep a
//! `std::sync::Mutex` guard or a thread-local reference across a call
//! that can switch (`yield_now`, `sleep`, channel operations,
//! `maybe_yield`).

use std::any::Any;
use std::cell::Cell;
use std::collections::VecDeque;
use std::fmt;
use std::io;
use std::panic::{self, AssertUnwindSafe};
use std::ptr::{self, NonNull};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use crate::arch;
use crate::runq::RunQueue;
use crate::stack::{Stack, StackPool};
use crate::timers::Timers;

#[cfg(feature = "pause")]
#[path = "pause.rs"]
pub(crate) mod pause;

/// Runtime settings.
#[derive(Debug, Clone)]
pub struct Config {
    stack_size: usize,
    time_slice: Duration,
    max_free_stacks: usize,
    workers: usize,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            stack_size: 256 * 1024,
            time_slice: Duration::from_millis(10),
            max_free_stacks: 65_536,
            workers: thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(1),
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

    /// How many finished stacks to keep for reuse (default 65,536). Kept
    /// stacks are unmapped when `run` returns. Unmapping while worker
    /// threads run is slow (every CPU must flush its address cache), so a
    /// large pool is much faster than a small one.
    pub fn max_free_stacks(mut self, count: usize) -> Self {
        self.max_free_stacks = count;
        self
    }

    /// Number of worker threads, like Go's `GOMAXPROCS` (default: the
    /// number of CPUs). `workers(1)` gives a deterministic order.
    pub fn workers(mut self, count: usize) -> Self {
        self.workers = count.max(1);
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
    /// `run` was called from inside a running runtime.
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

// Spin states (Go's `_Grunnable`, `_Grunning`, `_Gwaiting`, plus the two
// steps of the parking handshake).
const RUNNABLE: u8 = 0;
const RUNNING: u8 = 1;
const PARKING: u8 = 2;
const PARKED: u8 = 3;
const NOTIFIED: u8 = 4;

/// Why a spin switched back to the scheduler.
#[derive(Debug, Clone, Copy)]
enum Stop {
    Yield,
    Park,
    Exit,
}

/// One spin (Go's G). Heap-allocated; whoever holds its `SpinRef` in a
/// run queue, a wait queue or a timer owns the right to run or wake it.
pub(crate) struct Spin {
    id: SpinId,
    /// Saved stack pointer while the spin is not running (Go's `g.sched`).
    sp: usize,
    /// Lowest usable address of the stack (Go's `stack.lo`).
    stack_lo: usize,
    stack: Option<Stack>,
    entry: Option<Box<dyn FnOnce() + Send>>,
    state: AtomicU8,
    shared: Arc<Shared>,
}

/// A pointer to a spin, passed between threads through locked queues.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct SpinRef(NonNull<Spin>);

// SAFETY: a spin is only touched by the thread that runs it, or through
// its atomic `state` and its `Arc<Shared>`, which are thread-safe.
unsafe impl Send for SpinRef {}
unsafe impl Sync for SpinRef {}

impl SpinRef {
    fn spin(&self) -> &Spin {
        // SAFETY: a `SpinRef` is only used while the spin is alive: spins
        // are freed by their own worker after they exit, and an exited
        // spin is in no queue, wait list or timer.
        unsafe { self.0.as_ref() }
    }
}

enum Outcome {
    Done,
    Deadlock(usize),
    Panic(Box<dyn Any + Send>),
}

#[derive(Clone, Copy)]
enum Place {
    /// The worker's `runnext` slot (Go's `runqput(.., next=true)`).
    Next,
    /// The back of the worker's local queue.
    Back,
}

/// State shared by all workers of one `run` (Go's `sched` + `allp`).
pub(crate) struct Shared {
    config: Config,
    global: Mutex<VecDeque<SpinRef>>,
    locals: Vec<Mutex<RunQueue<SpinRef>>>,
    timers: Mutex<Timers<SpinRef>>,
    /// Finished stacks shared by all workers (Go's global `gFree`).
    stacks: Mutex<StackPool>,
    /// Spins sitting in any run queue.
    runnable: AtomicUsize,
    /// Spins started and not finished.
    live: AtomicUsize,
    /// Pieces of outside work (see [`outside_work`]) not finished yet.
    outside: AtomicUsize,
    next_id: AtomicU64,
    /// Number of workers sleeping in `idle`; changed under `idle`'s lock.
    idle: Mutex<usize>,
    idle_count: AtomicUsize,
    /// Workers searching for work before they sleep (Go's `nmspinning`).
    spinning: AtomicUsize,
    wakeup: Condvar,
    shutdown: AtomicBool,
    outcome: Mutex<Option<Outcome>>,
    #[cfg(feature = "pause")]
    pause: pause::PauseCtl,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Shared {
    fn new(config: Config) -> Shared {
        let workers = config.workers;
        let config_max_free = config.max_free_stacks;
        Shared {
            config,
            global: Mutex::new(VecDeque::new()),
            locals: (0..workers).map(|_| Mutex::new(RunQueue::new())).collect(),
            timers: Mutex::new(Timers::new()),
            stacks: Mutex::new(StackPool::new(config_max_free)),
            runnable: AtomicUsize::new(0),
            live: AtomicUsize::new(0),
            outside: AtomicUsize::new(0),
            next_id: AtomicU64::new(1),
            idle: Mutex::new(0),
            idle_count: AtomicUsize::new(0),
            spinning: AtomicUsize::new(0),
            wakeup: Condvar::new(),
            shutdown: AtomicBool::new(false),
            outcome: Mutex::new(None),
            #[cfg(feature = "pause")]
            pause: pause::PauseCtl::new(),
        }
    }

    /// Put a runnable spin in a queue and wake an idle worker to help
    /// (Go's `runqput` + `wakep`). `local` is the pushing worker's id, or
    /// `None` from a thread that is not a worker of this runtime.
    fn push(&self, spin: SpinRef, place: Place, local: Option<usize>) {
        match local {
            Some(id) => {
                let mut q = lock(&self.locals[id]);
                match place {
                    Place::Next => q.push_next(spin),
                    Place::Back => q.push_back(spin),
                }
            }
            None => lock(&self.global).push_back(spin),
        }
        // Increment before looking for sleepers; `idle` does the opposite.
        // With SeqCst on both sides, one of them always sees the other.
        self.runnable.fetch_add(1, Ordering::SeqCst);
        self.wake_one();
    }

    /// Wake a sleeping worker, unless one is already searching: that one
    /// will find the work (Go's `wakep` checks `nmspinning` the same way).
    fn wake_one(&self) {
        if self.spinning.load(Ordering::SeqCst) == 0 && self.idle_count.load(Ordering::SeqCst) > 0 {
            let _guard = lock(&self.idle);
            self.wakeup.notify_one();
        }
    }

    /// Record how the run ended (the first outcome wins) and stop all workers.
    fn finish(&self, outcome: Outcome) {
        {
            let mut slot = lock(&self.outcome);
            if slot.is_none() {
                *slot = Some(outcome);
            }
        }
        self.shutdown.store(true, Ordering::SeqCst);
        let _guard = lock(&self.idle);
        self.wakeup.notify_all();
    }
}

/// Per-thread worker state (Go's M with its P).
struct Worker {
    id: usize,
    shared: Arc<Shared>,
    /// The scheduler's saved stack pointer while a spin runs (Go's `g0.sched`).
    sched_sp: usize,
    current: Option<SpinRef>,
    stop: Option<Stop>,
    slice_start: Instant,
    ticks: u32,
    rounds: u32,
    /// A small per-worker cache in front of `Shared::stacks` (Go's `p.gFree`).
    pool: StackPool,
    rng: u64,
}

/// Stacks a worker keeps for itself before using the shared pool.
const LOCAL_STACKS: usize = 32;

thread_local! {
    static WORKER: Cell<*mut Worker> = const { Cell::new(ptr::null_mut()) };
}

/// The worker of the current thread, or null.
///
/// Never inlined, and always called again after a switch: a spin may wake
/// up on another thread, so a worker pointer read before a switch is
/// stale after it.
#[inline(never)]
fn worker_ptr() -> *mut Worker {
    std::hint::black_box(WORKER.with(|w| w.get()))
}

fn current_worker() -> Option<&'static mut Worker> {
    let w = worker_ptr();
    // SAFETY: the pointer is set by `worker_main` for the life of the
    // worker, on this thread only. Callers do not keep the reference
    // across a switch.
    if w.is_null() {
        None
    } else {
        Some(unsafe { &mut *w })
    }
}

/// Allocate a spin with its stack. The caller queues it.
fn new_spin(
    shared: &Arc<Shared>,
    pool: Option<&mut StackPool>,
    entry: Box<dyn FnOnce() + Send>,
) -> io::Result<SpinRef> {
    let cached = pool
        .and_then(StackPool::take)
        .or_else(|| lock(&shared.stacks).take());
    let stack = match cached {
        Some(stack) => stack,
        None => Stack::new(shared.config.stack_size)?,
    };
    let top = stack.top();
    let stack_lo = top - stack.usable();
    let spin = Box::new(Spin {
        id: SpinId(shared.next_id.fetch_add(1, Ordering::Relaxed)),
        sp: 0,
        stack_lo,
        stack: Some(stack),
        entry: Some(entry),
        state: AtomicU8::new(RUNNABLE),
        shared: Arc::clone(shared),
    });
    let ptr = NonNull::from(Box::leak(spin));
    // SAFETY: `top` ends a writable mapping much larger than 64 bytes, and
    // nobody else can see the spin yet.
    unsafe { (*ptr.as_ptr()).sp = arch::init_stack(top, spin_entry, ptr.as_ptr() as usize) };
    shared.live.fetch_add(1, Ordering::SeqCst);
    #[cfg(feature = "pause")]
    // SAFETY: the spin was just made and is alive.
    pause::spin_started(shared, unsafe { (*ptr.as_ptr()).id }, SpinRef(ptr));
    Ok(SpinRef(ptr))
}

/// The first Rust code on a new spin's stack, called by the trampoline.
unsafe extern "C" fn spin_entry(spin: usize) -> ! {
    let spin = spin as *mut Spin;
    // SAFETY: the running spin is only touched by its own thread.
    let entry = unsafe { (*spin).entry.take() }.expect("spinor: spin started twice");
    // A panic must never unwind into the assembly below us. Catch it here
    // and hand it to `run`, which raises it again.
    if let Err(payload) = panic::catch_unwind(AssertUnwindSafe(entry)) {
        let shared = unsafe { Arc::clone(&(*spin).shared) };
        shared.finish(Outcome::Panic(payload));
    }
    unsafe { switch_to_scheduler(Stop::Exit) };
    // The scheduler never resumes an exited spin.
    std::process::abort();
}

/// Leave the current spin (Go's `mcall`). Returns when the spin is
/// resumed, possibly on another worker thread.
///
/// # Safety
///
/// Must be called on a spin's stack.
unsafe fn switch_to_scheduler(why: Stop) {
    let (save, load) = {
        let w = current_worker().expect("spinor: not on a worker thread");
        w.stop = Some(why);
        let spin = w.current.expect("spinor: not inside a spin");
        (unsafe { &raw mut (*spin.0.as_ptr()).sp }, w.sched_sp)
    };
    // SAFETY: `save` is the running spin's own field; `load` is this
    // worker's scheduler stack.
    unsafe { arch::switch(save, load) };
}

fn worker_main(shared: Arc<Shared>, id: usize) {
    let pool = StackPool::new(LOCAL_STACKS);
    let mut worker = Box::new(Worker {
        id,
        shared,
        sched_sp: 0,
        current: None,
        stop: None,
        slice_start: Instant::now(),
        ticks: 0,
        rounds: 0,
        pool,
        rng: 0x9e37_79b9_7f4a_7c15 ^ (id as u64 + 1),
    });
    let w: *mut Worker = &mut *worker;
    WORKER.with(|c| c.set(w));
    loop {
        // SAFETY: only this thread uses the worker; no reference is kept
        // across the switch inside `run_spin`.
        let shared = unsafe { Arc::clone(&(*w).shared) };
        if shared.shutdown.load(Ordering::SeqCst) {
            break;
        }
        // During a pause a worker looks for no work, starts no spin and
        // fires no timer.
        #[cfg(feature = "pause")]
        if !pause::begin_work(&shared) {
            continue;
        }
        let found = find_work(unsafe { &mut *w }).or_else(|| search(unsafe { &mut *w }, &shared));
        match found {
            Some(spin) => {
                unsafe { run_spin(w, spin) };
                // The spin is settled now (queued, parked or gone).
                #[cfg(feature = "pause")]
                pause::end_work(&shared);
            }
            None => {
                #[cfg(feature = "pause")]
                pause::end_work(&shared);
                if !idle(&shared) {
                    break;
                }
            }
        }
    }
    WORKER.with(|c| c.set(ptr::null_mut()));
    // Hand the cached stacks to the shared pool; `run` unmaps them once all
    // workers have stopped.
    let mut shared_pool = lock(&worker.shared.stacks);
    for stack in worker.pool.drain() {
        drop(shared_pool.give(stack));
    }
}

/// Go's `findRunnable`, without the blocking part.
fn find_work(w: &mut Worker) -> Option<SpinRef> {
    let shared = Arc::clone(&w.shared);
    w.rounds = w.rounds.wrapping_add(1);
    fire_timers(&shared);

    let take = |spin: SpinRef| {
        shared.runnable.fetch_sub(1, Ordering::SeqCst);
        spin
    };
    // Fairness: look at the global queue first now and then.
    if w.rounds.is_multiple_of(61)
        && let Some(spin) = lock(&shared.global).pop_front()
    {
        return Some(take(spin));
    }
    if let Some(spin) = lock(&shared.locals[w.id]).pop() {
        return Some(take(spin));
    }
    // A batch from the global queue: a fair share, at most 128.
    let batch: Vec<SpinRef> = {
        let mut global = lock(&shared.global);
        let n = (global.len() / shared.locals.len() + 1)
            .min(128)
            .min(global.len());
        global.drain(..n).collect()
    };
    if let Some((&first, rest)) = batch.split_first() {
        lock(&shared.locals[w.id]).extend(rest.iter().copied());
        return Some(take(first));
    }
    // Steal half of another worker's queue, starting at a random victim.
    let workers = shared.locals.len();
    for round in 0..2 {
        w.rng ^= w.rng << 13;
        w.rng ^= w.rng >> 7;
        w.rng ^= w.rng << 17;
        let start = (w.rng % workers as u64) as usize;
        for k in 0..workers {
            let victim = (start + k) % workers;
            if victim == w.id {
                continue;
            }
            let stolen = lock(&shared.locals[victim]).steal_half(round == 1);
            if let Some((&first, rest)) = stolen.split_first() {
                lock(&shared.locals[w.id]).extend(rest.iter().copied());
                return Some(take(first));
            }
        }
    }
    None
}

/// Before sleeping, keep looking for a short while as a "spinning" worker.
/// Sleeping and waking a thread costs two system calls; work often shows
/// up within microseconds (a reply on a channel, a spin just started).
fn search(w: &mut Worker, shared: &Shared) -> Option<SpinRef> {
    if shared.locals.len() == 1 {
        return None;
    }
    shared.spinning.fetch_add(1, Ordering::SeqCst);
    let mut found = None;
    for round in 0..64 {
        if shared.shutdown.load(Ordering::SeqCst) {
            break;
        }
        if shared.runnable.load(Ordering::SeqCst) > 0 {
            found = find_work(w);
            if found.is_some() {
                break;
            }
        }
        if round < 32 {
            std::hint::spin_loop();
        } else {
            thread::yield_now();
        }
    }
    shared.spinning.fetch_sub(1, Ordering::SeqCst);
    found
}

fn fire_timers(shared: &Shared) {
    let due = match shared.timers.try_lock() {
        Ok(mut timers) => timers.pop_due(Instant::now()),
        Err(_) => return, // another worker is firing them
    };
    // To the back of the queue, in deadline order. With `runnext`, each
    // wake would push the one before it back, so timers that fall due
    // together (a late wake-up on a busy machine) would run newest first.
    for spin in due {
        wake_to(spin, Place::Back);
    }
}

/// Sleep until there may be work. Returns false when the run is over.
fn idle(shared: &Shared) -> bool {
    let mut sleeping = lock(&shared.idle);
    *sleeping += 1;
    shared.idle_count.fetch_add(1, Ordering::SeqCst);
    let keep_going = loop {
        if shared.shutdown.load(Ordering::SeqCst) {
            break false;
        }
        if shared.runnable.load(Ordering::SeqCst) > 0 {
            break true;
        }
        let deadline = lock(&shared.timers).next_deadline();
        let now = Instant::now();
        if deadline.is_some_and(|d| d <= now) {
            break true;
        }
        if deadline.is_none()
            && *sleeping == shared.locals.len()
            && shared.outside.load(Ordering::SeqCst) == 0
        {
            // Every worker is idle, nothing is queued, no timer is set and
            // no outside work can wake a spin: the spins still alive can
            // never run again (Go's `checkdead`).
            let live = shared.live.load(Ordering::SeqCst);
            let outcome = if live == 0 {
                Outcome::Done
            } else {
                Outcome::Deadlock(live)
            };
            let mut slot = lock(&shared.outcome);
            if slot.is_none() {
                *slot = Some(outcome);
            }
            drop(slot);
            shared.shutdown.store(true, Ordering::SeqCst);
            shared.wakeup.notify_all();
            break false;
        }
        sleeping = match deadline {
            Some(d) => {
                shared
                    .wakeup
                    .wait_timeout(sleeping, d - now)
                    .unwrap_or_else(PoisonError::into_inner)
                    .0
            }
            None => shared
                .wakeup
                .wait(sleeping)
                .unwrap_or_else(PoisonError::into_inner),
        };
    };
    *sleeping -= 1;
    shared.idle_count.fetch_sub(1, Ordering::SeqCst);
    keep_going
}

/// Run one spin until it stops, then act on why (Go's `execute` + `gogo`,
/// then `gosched_m`, `park_m` or `goexit0`).
///
/// # Safety
///
/// `w` is this thread's worker and we are on its scheduler stack.
unsafe fn run_spin(w: *mut Worker, spin: SpinRef) {
    #[cfg(feature = "pause")]
    {
        // SAFETY: as below, only this thread uses the worker.
        let w = unsafe { &mut *w };
        if !pause::enter_run(&w.shared, w.id, spin) {
            // Shut down during a pause: queue it so `run` frees it.
            lock(&w.shared.global).push_back(spin);
            return;
        }
    }
    let (save, load) = {
        let w = unsafe { &mut *w };
        w.current = Some(spin);
        w.slice_start = Instant::now();
        spin.spin().state.store(RUNNING, Ordering::Relaxed);
        // SAFETY: we own the runnable spin now (we took it from a queue).
        (&raw mut w.sched_sp, unsafe { (*spin.0.as_ptr()).sp })
    };
    // SAFETY: `load` was saved by `switch` or built by `init_stack`.
    unsafe { arch::switch(save, load) };

    // Back on this worker's scheduler stack.
    let w = unsafe { &mut *w };
    let spin = w.current.take().expect("spinor: lost the current spin");
    let shared = Arc::clone(&w.shared);
    match w
        .stop
        .take()
        .expect("spinor: spin stopped without a reason")
    {
        Stop::Yield => {
            spin.spin().state.store(RUNNABLE, Ordering::Release);
            shared.push(spin, Place::Back, Some(w.id));
        }
        Stop::Park => {
            // The spin is off its stack now. If a waker already came, run
            // it again; otherwise it waits for `wake`.
            let state = &spin.spin().state;
            if state
                .compare_exchange(PARKING, PARKED, Ordering::AcqRel, Ordering::Acquire)
                .is_err()
            {
                state.store(RUNNABLE, Ordering::Release);
                shared.push(spin, Place::Back, Some(w.id));
            }
        }
        Stop::Exit => {
            // Go's `goexit0`: free the stack from outside it.
            #[cfg(feature = "pause")]
            pause::spin_exited(&shared, spin.spin().id);
            // SAFETY: the spin has exited and is referenced nowhere else.
            let mut dead = unsafe { Box::from_raw(spin.0.as_ptr()) };
            if let Some(stack) = dead.stack.take()
                && let Some(stack) = w.pool.give(stack)
            {
                // Dropping (unmapping) a stack is the slow last resort.
                drop(lock(&shared.stacks).give(stack));
            }
            drop(dead);
            if shared.live.fetch_sub(1, Ordering::SeqCst) == 1 {
                shared.finish(Outcome::Done);
            }
        }
    }
}

/// Make a parked spin runnable; it runs next on the waking worker (Go's
/// `goready`). Safe to call from any thread.
pub(crate) fn wake(spin: SpinRef) {
    wake_to(spin, Place::Next);
}

/// Make a parked spin runnable at `place` in the waking worker's queue.
fn wake_to(spin: SpinRef, place: Place) {
    let state = &spin.spin().state;
    loop {
        match state.load(Ordering::Acquire) {
            PARKED => {
                if state
                    .compare_exchange(PARKED, RUNNABLE, Ordering::AcqRel, Ordering::Acquire)
                    .is_ok()
                {
                    let shared = Arc::clone(&spin.spin().shared);
                    let local = current_worker()
                        .filter(|w| Arc::ptr_eq(&w.shared, &shared))
                        .map(|w| w.id);
                    shared.push(spin, place, local);
                    return;
                }
            }
            PARKING => {
                if state
                    .compare_exchange(PARKING, NOTIFIED, Ordering::AcqRel, Ordering::Acquire)
                    .is_ok()
                {
                    return;
                }
            }
            other => panic!("spinor: wake of a spin that is not waiting (state {other})"),
        }
    }
}

/// The running spin, if called from a spin.
pub(crate) fn current_spin() -> Option<SpinRef> {
    current_worker().and_then(|w| w.current)
}

/// First half of parking: mark the current spin `PARKING`. Call it while
/// still holding the lock that guards the wait list it joined, then
/// release the lock, then call [`park`].
pub(crate) fn prepare_park() {
    let spin = current_spin().expect("spinor: park outside a spin");
    #[cfg(feature = "pause")]
    pause::check_may_switch(spin);
    spin.spin().state.store(PARKING, Ordering::Release);
}

/// Second half of parking (Go's `gopark`): switch away until [`wake`].
pub(crate) fn park() {
    assert!(current_spin().is_some(), "spinor: park outside a spin");
    unsafe { switch_to_scheduler(Stop::Park) };
}

/// Run `main` as the first spin with the default [`Config`] (one worker
/// thread per CPU), and return when every spin has finished.
///
/// Unlike Go, the program does not stop when `main` returns: `run` waits
/// for all spins. A panic in any spin stops the runtime and continues
/// unwinding out of `run`.
pub fn run<F: FnOnce() + Send + 'static>(main: F) -> Result<(), RunError> {
    run_with(Config::default(), main)
}

/// [`run`] with explicit settings. The calling thread becomes worker 0;
/// `workers - 1` more threads are started and joined before returning.
pub fn run_with<F: FnOnce() + Send + 'static>(config: Config, main: F) -> Result<(), RunError> {
    if !worker_ptr().is_null() {
        return Err(RunError::Nested);
    }
    let workers = config.workers;
    let shared = Arc::new(Shared::new(config));
    let first = new_spin(&shared, None, Box::new(main)).map_err(RunError::Stack)?;
    shared.push(first, Place::Back, None);

    thread::scope(|scope| {
        for id in 1..workers {
            let shared = Arc::clone(&shared);
            thread::Builder::new()
                .name(format!("spinor-worker-{id}"))
                .spawn_scoped(scope, move || worker_main(shared, id))
                .expect("spinor: cannot start a worker thread");
        }
        worker_main(Arc::clone(&shared), 0);
    });

    // Free spins still queued (after a panic). Spins parked on a channel or
    // a timer are leaked: values on their stacks are never dropped.
    let mut leftovers: Vec<SpinRef> = lock(&shared.global).drain(..).collect();
    for q in &shared.locals {
        let mut q = lock(q);
        while let Some(spin) = q.pop() {
            leftovers.push(spin);
        }
    }
    for spin in leftovers {
        // SAFETY: queued spins are referenced only by the queue we drained.
        drop(unsafe { Box::from_raw(spin.0.as_ptr()) });
    }

    // Unmap pooled stacks now, with only this thread left.
    drop(lock(&shared.stacks).drain().collect::<Vec<_>>());

    let outcome = lock(&shared.outcome).take();
    match outcome {
        None | Some(Outcome::Done) => Ok(()),
        Some(Outcome::Deadlock(blocked)) => Err(RunError::Deadlock { blocked }),
        Some(Outcome::Panic(payload)) => panic::resume_unwind(payload),
    }
}

/// Start `f` as a new spin and return its id. Like Go's `go f()`, it goes
/// into the current worker's `runnext` slot, and an idle worker may steal it.
///
/// # Panics
///
/// Outside a spin, or if no stack can be mapped.
pub fn spin<F: FnOnce() + Send + 'static>(f: F) -> SpinId {
    let w = current_worker()
        .filter(|w| w.current.is_some())
        .expect("spinor::spin called outside a spin");
    let shared = Arc::clone(&w.shared);
    match new_spin(&shared, Some(&mut w.pool), Box::new(f)) {
        Ok(spin) => {
            let id = spin.spin().id;
            shared.push(spin, Place::Next, Some(w.id));
            id
        }
        Err(err) => panic!("spinor: cannot map a spin stack: {err}"),
    }
}

/// Give other spins a turn (Go's `runtime.Gosched`). Outside a spin it does
/// nothing.
pub fn yield_now() {
    if let Some(_spin) = current_spin() {
        #[cfg(feature = "pause")]
        pause::check_may_switch(_spin);
        unsafe { switch_to_scheduler(Stop::Yield) };
    }
}

/// Yield only if the current spin has used up its time slice. Cheap enough
/// to call in every loop iteration: it reads the clock every 64 calls.
/// This is spinor's stand-in for Go's preemption check.
pub fn maybe_yield() {
    let Some(w) = current_worker().filter(|w| w.current.is_some()) else {
        return;
    };
    w.ticks = w.ticks.wrapping_add(1);
    let due = w.ticks % 64 == 0 && w.slice_start.elapsed() >= w.shared.config.time_slice;
    if due {
        yield_now();
    }
}

/// Park the current spin for at least `duration`. Outside a spin it sleeps
/// the thread.
pub fn sleep(duration: Duration) {
    let Some(spin) = current_spin() else {
        thread::sleep(duration);
        return;
    };
    if duration.is_zero() {
        yield_now();
        return;
    }
    let shared = Arc::clone(&spin.spin().shared);
    {
        let mut timers = lock(&shared.timers);
        timers.add(Instant::now() + duration, spin);
        prepare_park();
    }
    // An idle worker may be sleeping without a deadline; let it recompute.
    shared.wake_one();
    park();
}

/// The id of the running spin, or `None` outside a spin.
pub fn current() -> Option<SpinId> {
    current_spin().map(|s| s.spin().id)
}

/// Number of spins that have started and not finished, including the
/// current one. Zero outside a spin.
pub fn live_spins() -> usize {
    current_spin().map_or(0, |s| s.spin().shared.live.load(Ordering::SeqCst))
}

/// Bytes left on the current spin's stack, or `None` outside a spin.
///
/// Rust cannot grow a spin's stack, so code that recurses deeply (like an
/// interpreter) can check this and fail cleanly before it reaches the
/// guard page. It plays the role of Go's `stackguard0` check.
#[inline(never)]
pub fn stack_remaining() -> Option<usize> {
    let spin = current_spin()?;
    let marker = 0u8;
    let here = std::hint::black_box(&marker) as *const u8 as usize;
    Some(here.saturating_sub(spin.spin().stack_lo))
}

/// Worker threads of the runtime the current spin belongs to.
pub fn workers() -> usize {
    current_spin().map_or(0, |s| s.spin().shared.locals.len())
}

/// A promise that work outside the runtime, such as a thread waiting on
/// the network, will wake a spin later. Made by [`outside_work`].
///
/// While one is alive, a run with every spin asleep and no timer set is
/// not a deadlock: the workers wait instead. Wake the spin (for example
/// by sending on a buffered [`Chan`](crate::Chan)) before dropping the
/// guard, so the runtime never sees a moment with neither.
#[must_use = "the outside work ends when this guard is dropped"]
pub struct OutsideWork {
    shared: Option<Arc<Shared>>,
}

/// Tell the runtime that outside work is pending, until the returned guard
/// is dropped. Go's netpoller plays this role in Go's `checkdead`.
///
/// Outside a spin the guard does nothing.
pub fn outside_work() -> OutsideWork {
    let shared = current_spin().map(|s| Arc::clone(&s.spin().shared));
    if let Some(shared) = &shared {
        shared.outside.fetch_add(1, Ordering::SeqCst);
    }
    OutsideWork { shared }
}

impl Drop for OutsideWork {
    fn drop(&mut self) {
        if let Some(shared) = self.shared.take() {
            shared.outside.fetch_sub(1, Ordering::SeqCst);
            // Idle workers may be waiting with no deadline only because of
            // this work: let them check for a deadlock again.
            let _guard = lock(&shared.idle);
            shared.wakeup.notify_all();
        }
    }
}

impl fmt::Debug for OutsideWork {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OutsideWork")
            .field("active", &self.shared.is_some())
            .finish()
    }
}

/// Run `f` on a new OS thread while the current spin waits, and return
/// its result. The worker thread runs other spins meanwhile, so `f` may
/// block (on a socket, a pipe, a slow disk). A panic in `f` continues in
/// the caller. Outside a spin, `f` runs on the calling thread.
///
/// ```
/// spinor::run(|| {
///     let n = spinor::run_outside(|| {
///         std::thread::sleep(std::time::Duration::from_millis(1));
///         7
///     });
///     assert_eq!(n, 7);
/// })
/// .unwrap();
/// ```
pub fn run_outside<T, F>(f: F) -> T
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    if current_spin().is_none() {
        return f();
    }
    let guard = outside_work();
    let done = crate::Chan::new(1);
    let tx = done.clone();
    thread::Builder::new()
        .name("spinor-outside".into())
        .spawn(move || {
            let result = panic::catch_unwind(AssertUnwindSafe(f));
            // The buffer has room, so this never waits.
            let _ = tx.send(result);
            drop(guard);
        })
        .expect("spinor: cannot start a thread for outside work");
    match done
        .recv()
        .expect("spinor: outside work ended without a result")
    {
        Ok(value) => value,
        Err(payload) => panic::resume_unwind(payload),
    }
}
