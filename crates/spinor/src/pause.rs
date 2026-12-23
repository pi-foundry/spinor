//! The optional pause hook (Cargo feature `pause`).
//!
//! [`pause_all`] holds every spin of the runtime still, except the spin that
//! calls it, and returns a [`Paused`] guard. While the guard lives, the
//! caller can list the spins, the channels and the run queues as plain
//! data. Dropping the guard lets every spin run again.
//!
//! The hook does not save anything. A spin's stack is native machine code
//! state, which Rust cannot turn into data. A host whose spins keep their
//! own state as data (an interpreter, or a compiler that does so) can use
//! these lists, together with its own frames, to save a whole group of spins
//! and rebuild it later with [`spin`](crate::spin) and
//! [`Chan::from_parts`](crate::Chan::from_parts).
//!
//! How the pause works: spins are cooperative, so a spin can only stop where
//! it already switches (a yield, a sleep, a channel call, its end). The
//! pausing spin raises a flag, then waits until every other worker is quiet:
//! asleep, waiting at the flag, or holding a spin it took from a queue and
//! has not started (such a spin is listed as runnable on that worker). A
//! worker that finds the flag raised does not look for work, start a spin
//! or fire timers until the flag is lowered. A spin that loops without ever
//! switching delays the pause until it does.
//!
//! Cost: without the feature, none of this is compiled. With it, a worker
//! does a few atomic operations each time it looks for work, and spawning a spin
//! or making a channel inside a spin takes one more lock.

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::marker::PhantomData;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use super::{
    NOTIFIED, PARKED, PARKING, RUNNABLE, RUNNING, Shared, SpinId, SpinRef, current_spin, lock,
};

/// Identifies a channel. Ids are unique within the process and never reused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ChanId(pub(crate) u64);

impl ChanId {
    pub fn as_u64(self) -> u64 {
        self.0
    }
}

impl fmt::Display for ChanId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "chan {}", self.0)
    }
}

/// Why [`pause_all`] did not pause.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PauseError {
    /// Called outside a spin. Only a spin of the runtime can pause it.
    NotInSpin,
    /// Another spin (or this one) already holds a pause.
    AlreadyPaused,
}

impl fmt::Display for PauseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PauseError::NotInSpin => f.write_str("spinor::pause_all called outside a spin"),
            PauseError::AlreadyPaused => f.write_str("the runtime is already paused"),
        }
    }
}

impl std::error::Error for PauseError {}

/// What a spin is doing at the pause.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpinState {
    /// The spin that called [`pause_all`].
    Running,
    /// Ready to run: in a run queue, or about to start on a worker.
    Runnable,
    /// Waiting to send on this channel.
    Sending(ChanId),
    /// Waiting to receive from this channel.
    Receiving(ChanId),
    /// In [`sleep`](crate::sleep) until this time.
    Sleeping { until: Instant },
    /// Waiting for something this hook cannot name, such as a channel made
    /// outside any spin and never used by one.
    Parked,
}

/// One spin at the pause.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpinInfo {
    pub id: SpinId,
    pub state: SpinState,
}

/// One channel at the pause. The values themselves are not listed: they
/// have the channel's own type. Hold a `Chan` handle to read them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChanInfo {
    pub id: ChanId,
    pub cap: usize,
    /// Values in the buffer.
    pub len: usize,
    pub closed: bool,
    /// Spins waiting to send, oldest first.
    pub senders: Vec<SpinId>,
    /// Spins waiting to receive, oldest first.
    pub receivers: Vec<SpinId>,
}

/// One channel's full contents, read with [`Chan::view`](crate::Chan::view).
///
/// Besides the buffer, a channel can hold values *between* spins: a sender
/// handed a value straight to a waiting receiver, which was woken but has
/// not run yet; or a receiver took a waiting sender's value, and the sender
/// has not run yet to see that its send went through. A host that saves a
/// group of spins must count these, or a message is lost or sent twice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChanView<T> {
    pub id: ChanId,
    pub cap: usize,
    pub closed: bool,
    /// Buffered values, oldest first.
    pub buffer: Vec<T>,
    /// Spins waiting to send, oldest first, with the value each will send.
    pub senders: Vec<(SpinId, T)>,
    /// Spins waiting to receive, oldest first.
    pub receivers: Vec<SpinId>,
    /// Receivers already woken with their result: `Some(value)`, or `None`
    /// when the channel was closed. Their `recv` returns this when they run.
    pub delivered: Vec<(SpinId, Option<T>)>,
    /// Senders already woken with their result: `Ok(())` when the value was
    /// taken, or the value back when the channel was closed.
    pub accepted: Vec<(SpinId, Result<(), T>)>,
}

/// The id of a spin known to be alive.
pub(crate) fn spin_id(spin: SpinRef) -> SpinId {
    spin.spin().id
}

/// The run queues at the pause, in the order each worker would take spins.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunQueueInfo {
    /// One list per worker: a spin it was about to start (if any), its
    /// `runnext` slot, then its local queue.
    pub workers: Vec<Vec<SpinId>>,
    /// The global queue, which workers take from in batches.
    pub global: Vec<SpinId>,
}

/// The pause state inside [`Shared`].
pub(crate) struct PauseCtl {
    /// Raised by the pausing spin.
    requested: AtomicBool,
    /// Workers between looking for work and settling the spin they ran.
    /// A worker outside this stretch holds no spin.
    active: AtomicUsize,
    /// Id of the pausing spin, or 0.
    pauser: AtomicU64,
    /// Spins a worker took from a queue and holds until the pause ends.
    held: Mutex<Vec<(usize, SpinRef)>>,
    cv: Condvar,
    /// Every live spin, by id.
    spins: Mutex<BTreeMap<u64, SpinRef>>,
    /// Channels used by spins of this runtime.
    chans: Mutex<Vec<Arc<ChanEntry>>>,
}

impl PauseCtl {
    pub(crate) fn new() -> PauseCtl {
        PauseCtl {
            requested: AtomicBool::new(false),
            active: AtomicUsize::new(0),
            pauser: AtomicU64::new(0),
            held: Mutex::new(Vec::new()),
            cv: Condvar::new(),
            spins: Mutex::new(BTreeMap::new()),
            chans: Mutex::new(Vec::new()),
        }
    }

    fn wake_waiters(&self) {
        let _guard = lock(&self.held);
        self.cv.notify_all();
    }
}

/// What a channel reports at a pause, with waiting spins as `SpinRef`s.
pub(crate) struct ChanSnapshot {
    pub(crate) id: ChanId,
    pub(crate) cap: usize,
    pub(crate) len: usize,
    pub(crate) closed: bool,
    pub(crate) senders: Vec<SpinRef>,
    pub(crate) receivers: Vec<SpinRef>,
}

/// A registered channel: a weak pointer without its value type, and the
/// two functions (made for that type) that read and release it.
pub(crate) struct ChanEntry {
    ptr: *const (),
    probe: unsafe fn(*const ()) -> Option<ChanSnapshot>,
    alive: unsafe fn(*const ()) -> bool,
    release: unsafe fn(*const ()),
}

impl ChanEntry {
    /// # Safety
    ///
    /// `ptr` comes from `Weak::into_raw` of the type that `probe`, `alive`
    /// and `release` were made for. `probe` is only called during a pause
    /// (see `chan.rs` for why that matters).
    pub(crate) unsafe fn new(
        ptr: *const (),
        probe: unsafe fn(*const ()) -> Option<ChanSnapshot>,
        alive: unsafe fn(*const ()) -> bool,
        release: unsafe fn(*const ()),
    ) -> ChanEntry {
        ChanEntry {
            ptr,
            probe,
            alive,
            release,
        }
    }

    /// Only during a pause.
    fn probe(&self) -> Option<ChanSnapshot> {
        // SAFETY: see `ChanEntry::new`; callers hold a pause.
        unsafe { (self.probe)(self.ptr) }
    }

    fn alive(&self) -> bool {
        // SAFETY: see `ChanEntry::new`; this reads only the strong count.
        unsafe { (self.alive)(self.ptr) }
    }
}

impl Drop for ChanEntry {
    fn drop(&mut self) {
        // SAFETY: `ptr` is released once, here. Releasing a weak pointer
        // never drops a value of the channel's type.
        unsafe { (self.release)(self.ptr) }
    }
}

// SAFETY: an entry reads a channel's length, capacity, closed flag and
// waiting spins under the channel's own lock, and releases only the weak
// count. Its probe upgrades the weak pointer, and only during a pause; see
// `chan.rs` for why dropping that upgrade is safe on the pausing thread.
unsafe impl Send for ChanEntry {}
unsafe impl Sync for ChanEntry {}

/// Remember a new spin (called when it is made).
pub(crate) fn spin_started(shared: &Shared, id: SpinId, spin: SpinRef) {
    lock(&shared.pause.spins).insert(id.0, spin);
}

/// Forget a spin (called when it exits, before it is freed). A spin that
/// exits while it holds a pause (the guard was leaked) ends the pause.
pub(crate) fn spin_exited(shared: &Shared, id: SpinId) {
    lock(&shared.pause.spins).remove(&id.0);
    let ctl = &shared.pause;
    if ctl.pauser.load(Ordering::SeqCst) == id.0 {
        ctl.pauser.store(0, Ordering::SeqCst);
        ctl.requested.store(false, Ordering::SeqCst);
        ctl.wake_waiters();
    }
}

/// Register a channel with the runtime of the current spin. Returns false
/// outside a spin.
pub(crate) fn register_chan(entry: ChanEntry) -> bool {
    let Some(spin) = current_spin() else {
        return false;
    };
    let shared = &spin.spin().shared;
    let mut chans = lock(&shared.pause.chans);
    // Drop channels that are gone now and then, so the list stays short.
    if chans.len() >= 64 && chans.len().is_power_of_two() {
        chans.retain(|c| c.alive());
    }
    chans.push(Arc::new(entry));
    true
}

/// Before a worker looks for work. Waits while a pause is on. Returns
/// false if the runtime shut down meanwhile (then the worker is not active).
pub(crate) fn begin_work(shared: &Shared) -> bool {
    let ctl = &shared.pause;
    loop {
        // Count ourselves first, then look at the flag. The pausing spin
        // raises the flag first, then looks at the count. With SeqCst on
        // both sides, at least one of the two sees the other.
        ctl.active.fetch_add(1, Ordering::SeqCst);
        if !ctl.requested.load(Ordering::SeqCst) {
            return true;
        }
        ctl.active.fetch_sub(1, Ordering::SeqCst);
        ctl.wake_waiters();
        if !wait_for_resume(shared) {
            return false;
        }
    }
}

/// After a worker settled the spin it ran, or found no work.
pub(crate) fn end_work(shared: &Shared) {
    let ctl = &shared.pause;
    ctl.active.fetch_sub(1, Ordering::SeqCst);
    if ctl.requested.load(Ordering::SeqCst) {
        ctl.wake_waiters();
    }
}

/// Before a worker switches into `spin`, which it took from a queue. If a
/// pause is on, the spin is listed as held by this worker until the pause
/// ends. Returns false if the runtime shut down meanwhile.
pub(crate) fn enter_run(shared: &Shared, worker: usize, spin: SpinRef) -> bool {
    let ctl = &shared.pause;
    if !ctl.requested.load(Ordering::SeqCst) {
        return true;
    }
    // Everything below happens under the `held` lock, which the pausing
    // spin also holds when it counts active workers. So it never sees this
    // worker inactive while the spin is missing from `held`.
    let mut held = lock(&ctl.held);
    held.push((worker, spin));
    ctl.active.fetch_sub(1, Ordering::SeqCst);
    ctl.cv.notify_all();
    loop {
        let shutdown = shared.shutdown.load(Ordering::SeqCst);
        if shutdown || !ctl.requested.load(Ordering::SeqCst) {
            ctl.active.fetch_add(1, Ordering::SeqCst);
            held.retain(|(_, s)| *s != spin);
            return !shutdown;
        }
        held = ctl
            .cv
            .wait_timeout(held, Duration::from_millis(5))
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .0;
    }
}

/// Wait until no pause is on. False if the runtime shut down.
fn wait_for_resume(shared: &Shared) -> bool {
    let ctl = &shared.pause;
    let mut held = lock(&ctl.held);
    while ctl.requested.load(Ordering::SeqCst) {
        if shared.shutdown.load(Ordering::SeqCst) {
            return false;
        }
        held = ctl
            .cv
            .wait_timeout(held, Duration::from_millis(5))
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .0;
    }
    !shared.shutdown.load(Ordering::SeqCst)
}

/// Called before the current spin yields or parks. The pausing spin must
/// not switch away: nothing else could run to resume it.
pub(crate) fn check_may_switch(spin: SpinRef) {
    let s = spin.spin();
    let ctl = &s.shared.pause;
    if ctl.requested.load(Ordering::SeqCst) && ctl.pauser.load(Ordering::SeqCst) == s.id.0 {
        panic!(
            "spinor: a spin cannot yield, sleep or wait on a channel while it holds a pause \
             (drop the Paused guard first)"
        );
    }
}

/// Hold every other spin of the runtime still and return a guard that lists
/// them. Call it from a spin. Dropping the guard resumes the runtime.
///
/// While you hold the guard, do not yield, sleep or use a channel that would
/// wait: the call panics, because no other spin could run to wake you. A
/// non-waiting channel operation (a send with buffer room, a receive of a
/// buffered value) is fine.
///
/// Work outside the runtime ([`run_outside`](crate::run_outside), other
/// threads) keeps going during a pause and can make spins runnable.
///
/// ```
/// spinor::run(|| {
///     let ch = spinor::Chan::new(1);
///     let tx = ch.clone();
///     spinor::spin(move || tx.send(1).unwrap());
///     spinor::yield_now(); // the new spin runs and fills the buffer
///     let paused = spinor::pause_all().unwrap();
///     let chans = paused.channels();
///     assert_eq!(chans.len(), 1);
///     assert_eq!(chans[0].len, 1);
///     drop(paused);
///     assert_eq!(ch.recv(), Some(1));
/// })
/// .unwrap();
/// ```
pub fn pause_all() -> Result<Paused, PauseError> {
    let spin = current_spin().ok_or(PauseError::NotInSpin)?;
    let me = spin.spin().id;
    let shared = Arc::clone(&spin.spin().shared);
    let ctl = &shared.pause;
    if ctl
        .requested
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Err(PauseError::AlreadyPaused);
    }
    ctl.pauser.store(me.0, Ordering::SeqCst);
    {
        let mut held = lock(&ctl.held);
        // The pausing spin's own worker is one of the active workers.
        while ctl.active.load(Ordering::SeqCst) > 1 && !shared.shutdown.load(Ordering::SeqCst) {
            held = ctl
                .cv
                .wait_timeout(held, Duration::from_millis(1))
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .0;
        }
    }
    Ok(Paused {
        shared,
        me,
        _not_send: PhantomData,
    })
}

/// A pause of the whole runtime, made by [`pause_all`]. Dropping it lets
/// every spin run again.
#[must_use = "the pause ends when this guard is dropped"]
pub struct Paused {
    shared: Arc<Shared>,
    me: SpinId,
    /// The guard belongs to the pausing spin's place in the runtime.
    _not_send: PhantomData<*const ()>,
}

impl Paused {
    /// The spin that holds this pause.
    pub fn holder(&self) -> SpinId {
        self.me
    }

    /// Every live spin, ordered by id, with what it is doing.
    pub fn spins(&self) -> Vec<SpinInfo> {
        let mut waiting: HashMap<SpinRef, SpinState> = HashMap::new();
        for c in self.snapshots() {
            for s in c.senders {
                waiting.insert(s, SpinState::Sending(c.id));
            }
            for r in c.receivers {
                waiting.insert(r, SpinState::Receiving(c.id));
            }
        }
        for (until, s) in lock(&self.shared.timers).entries() {
            waiting.entry(s).or_insert(SpinState::Sleeping { until });
        }
        let spins = lock(&self.shared.pause.spins);
        spins
            .values()
            .map(|&s| {
                let spin = s.spin();
                let state = if spin.id == self.me {
                    SpinState::Running
                } else {
                    match spin.state.load(Ordering::Acquire) {
                        RUNNABLE | NOTIFIED => SpinState::Runnable,
                        RUNNING => SpinState::Running,
                        PARKED | PARKING => waiting.get(&s).copied().unwrap_or(SpinState::Parked),
                        _ => SpinState::Parked,
                    }
                };
                SpinInfo { id: spin.id, state }
            })
            .collect()
    }

    /// Every channel used by a spin of this runtime and still alive, ordered
    /// by id.
    pub fn channels(&self) -> Vec<ChanInfo> {
        self.snapshots()
            .into_iter()
            .map(|c| ChanInfo {
                id: c.id,
                cap: c.cap,
                len: c.len,
                closed: c.closed,
                senders: c.senders.iter().map(|s| s.spin().id).collect(),
                receivers: c.receivers.iter().map(|s| s.spin().id).collect(),
            })
            .collect()
    }

    /// The run queues, in the order spins would be taken.
    pub fn run_queue(&self) -> RunQueueInfo {
        let held = lock(&self.shared.pause.held).clone();
        let workers = self
            .shared
            .locals
            .iter()
            .enumerate()
            .map(|(id, q)| {
                let mut list: Vec<SpinId> = held
                    .iter()
                    .filter(|(w, _)| *w == id)
                    .map(|(_, s)| s.spin().id)
                    .collect();
                list.extend(lock(q).iter().map(|s| s.spin().id));
                list
            })
            .collect();
        let global = lock(&self.shared.global)
            .iter()
            .map(|s| s.spin().id)
            .collect();
        RunQueueInfo { workers, global }
    }

    fn snapshots(&self) -> Vec<ChanSnapshot> {
        // Copy the list first: probing takes each channel's lock, and a
        // channel may be registering itself (lock order: channel, then list).
        let entries: Vec<Arc<ChanEntry>> = lock(&self.shared.pause.chans).clone();
        let mut out: Vec<ChanSnapshot> = entries.iter().filter_map(|e| e.probe()).collect();
        out.sort_by_key(|c| c.id);
        out
    }
}

impl Drop for Paused {
    fn drop(&mut self) {
        let ctl = &self.shared.pause;
        ctl.pauser.store(0, Ordering::SeqCst);
        ctl.requested.store(false, Ordering::SeqCst);
        ctl.wake_waiters();
        // Workers asleep with nothing to do may have missed spins made
        // runnable during the pause.
        let _guard = lock(&self.shared.idle);
        self.shared.wakeup.notify_all();
    }
}

impl fmt::Debug for Paused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Paused").field("holder", &self.me).finish()
    }
}
