//! Channels without `select`, following Go's `chansend`, `chanrecv` and
//! `closechan` (`src/runtime/chan.go`).
//!
//! The logic lives in [`ChanCore`], a pure state machine. Its methods never
//! switch spins. They return a decision, and [`Chan`] acts on it: wake a
//! spin, or park the current one.

use std::collections::VecDeque;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::sched::{self, SpinRef};

#[cfg(feature = "pause")]
use crate::sched::pause::{self, ChanEntry, ChanId, ChanSnapshot, ChanView};
#[cfg(feature = "pause")]
use std::sync::Weak;
#[cfg(feature = "pause")]
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// Channel ids, unique within the process.
#[cfg(feature = "pause")]
static NEXT_CHAN: AtomicU64 = AtomicU64::new(1);

/// What a send decided.
#[derive(Debug, PartialEq)]
pub(crate) enum SendStep<T, W> {
    /// The value went into the buffer.
    Done,
    /// The value went straight to a parked receiver, which must be woken.
    DoneWake(W),
    /// No room and no receiver: the sender is queued and must park.
    Park,
    /// It would have to wait, but the caller is not a spin. The value comes back.
    WouldBlock(T),
    /// The channel is closed. The value comes back.
    Closed(T),
}

/// What a receive decided.
#[derive(Debug, PartialEq)]
pub(crate) enum RecvStep<T, W> {
    Value(T),
    /// Got a value, and a parked sender must be woken.
    ValueWake(T, W),
    /// The receiver is queued and must park.
    Park,
    /// It would have to wait, but the caller is not a spin.
    WouldBlock,
    /// Closed and empty.
    Closed,
}

/// The state of one channel: a bounded buffer and two wait queues.
///
/// `W` identifies a waiting spin. A parked spin finds its result in
/// `recv_ready` or `send_ready` after it is woken.
pub(crate) struct ChanCore<T, W> {
    cap: usize,
    buf: VecDeque<T>,
    closed: bool,
    recvq: VecDeque<W>,
    sendq: VecDeque<(W, T)>,
    /// Results for woken receivers: `Some(value)`, or `None` when closed.
    recv_ready: Vec<(W, Option<T>)>,
    /// Results for woken senders: `Ok`, or the value back when closed.
    send_ready: Vec<(W, Result<(), T>)>,
    #[cfg(feature = "pause")]
    id: ChanId,
}

impl<T, W: Copy + PartialEq> ChanCore<T, W> {
    pub(crate) fn new(cap: usize) -> Self {
        ChanCore {
            cap,
            buf: VecDeque::with_capacity(cap),
            closed: false,
            recvq: VecDeque::new(),
            sendq: VecDeque::new(),
            recv_ready: Vec::new(),
            send_ready: Vec::new(),
            #[cfg(feature = "pause")]
            id: ChanId(NEXT_CHAN.fetch_add(1, Ordering::Relaxed)),
        }
    }

    /// `chansend`: closed, then a waiting receiver, then buffer room, then park.
    pub(crate) fn send(&mut self, me: Option<W>, value: T) -> SendStep<T, W> {
        if self.closed {
            return SendStep::Closed(value);
        }
        if let Some(receiver) = self.recvq.pop_front() {
            // Receivers only wait when the buffer is empty, so handing the
            // value over directly keeps FIFO order (Go's `send`).
            self.recv_ready.push((receiver, Some(value)));
            return SendStep::DoneWake(receiver);
        }
        if self.buf.len() < self.cap {
            self.buf.push_back(value);
            return SendStep::Done;
        }
        match me {
            Some(me) => {
                self.sendq.push_back((me, value));
                SendStep::Park
            }
            None => SendStep::WouldBlock(value),
        }
    }

    /// `chanrecv`: buffer first (even after close), then a waiting sender,
    /// then closed, then park.
    pub(crate) fn recv(&mut self, me: Option<W>) -> RecvStep<T, W> {
        if let Some(value) = self.buf.pop_front() {
            // A parked sender means the buffer was full: its value moves to
            // the tail of the buffer (Go's `recv`, buffered case).
            if let Some((sender, pending)) = self.sendq.pop_front() {
                self.buf.push_back(pending);
                self.send_ready.push((sender, Ok(())));
                return RecvStep::ValueWake(value, sender);
            }
            return RecvStep::Value(value);
        }
        if let Some((sender, value)) = self.sendq.pop_front() {
            // Unbuffered: take the value straight from the sender.
            self.send_ready.push((sender, Ok(())));
            return RecvStep::ValueWake(value, sender);
        }
        if self.closed {
            return RecvStep::Closed;
        }
        match me {
            Some(me) => {
                self.recvq.push_back(me);
                RecvStep::Park
            }
            None => RecvStep::WouldBlock,
        }
    }

    /// `closechan`: mark closed and return every waiting spin to wake.
    pub(crate) fn close(&mut self) -> Result<Vec<W>, CloseError> {
        if self.closed {
            return Err(CloseError);
        }
        self.closed = true;
        let mut wake = Vec::with_capacity(self.recvq.len() + self.sendq.len());
        for receiver in self.recvq.drain(..) {
            self.recv_ready.push((receiver, None));
            wake.push(receiver);
        }
        for (sender, value) in self.sendq.drain(..) {
            self.send_ready.push((sender, Err(value)));
            wake.push(sender);
        }
        Ok(wake)
    }

    pub(crate) fn take_recv_result(&mut self, me: W) -> Option<Option<T>> {
        let index = self.recv_ready.iter().position(|(w, _)| *w == me)?;
        Some(self.recv_ready.swap_remove(index).1)
    }

    pub(crate) fn take_send_result(&mut self, me: W) -> Option<Result<(), T>> {
        let index = self.send_ready.iter().position(|(w, _)| *w == me)?;
        Some(self.send_ready.swap_remove(index).1)
    }

    pub(crate) fn len(&self) -> usize {
        self.buf.len()
    }

    pub(crate) fn cap(&self) -> usize {
        self.cap
    }

    pub(crate) fn is_closed(&self) -> bool {
        self.closed
    }
}

/// A send on a closed channel. Go panics here; spinor returns the value.
#[derive(PartialEq, Eq)]
pub struct SendError<T>(pub T);

impl<T> fmt::Debug for SendError<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SendError(..)")
    }
}

impl<T> fmt::Display for SendError<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("send on closed channel")
    }
}

impl<T> std::error::Error for SendError<T> {}

/// A second `close` of the same channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CloseError;

impl fmt::Display for CloseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("close of closed channel")
    }
}

impl std::error::Error for CloseError {}

/// A Go-style channel between spins, safe to share between threads.
///
/// `Chan::new(0)` is unbuffered: a send waits for a receiver. `Chan::new(n)`
/// buffers up to `n` values. Clones share the same channel. An operation
/// that would have to wait panics when called outside a spin.
pub struct Chan<T> {
    core: Arc<Mutex<ChanCore<T, SpinRef>>>,
    /// Whether the pause hook knows this channel (shared by all clones).
    #[cfg(feature = "pause")]
    registered: Arc<AtomicBool>,
}

impl<T> Clone for Chan<T> {
    fn clone(&self) -> Self {
        Chan {
            core: Arc::clone(&self.core),
            #[cfg(feature = "pause")]
            registered: Arc::clone(&self.registered),
        }
    }
}

impl<T> fmt::Debug for Chan<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let core = self.lock();
        f.debug_struct("Chan")
            .field("len", &core.len())
            .field("cap", &core.cap())
            .field("closed", &core.is_closed())
            .finish()
    }
}

impl<T> Chan<T> {
    pub fn new(cap: usize) -> Self {
        let chan = Chan {
            core: Arc::new(Mutex::new(ChanCore::new(cap))),
            #[cfg(feature = "pause")]
            registered: Arc::new(AtomicBool::new(false)),
        };
        #[cfg(feature = "pause")]
        chan.register();
        chan
    }

    /// A channel that already holds `values` in its buffer, oldest first.
    /// A host uses it to rebuild channels it saved during a pause.
    ///
    /// # Panics
    ///
    /// If there are more values than `cap`.
    #[cfg(feature = "pause")]
    pub fn from_parts(cap: usize, values: impl IntoIterator<Item = T>) -> Self {
        let values: VecDeque<T> = values.into_iter().collect();
        assert!(
            values.len() <= cap,
            "spinor: Chan::from_parts got {} values for a buffer of {cap}",
            values.len()
        );
        let chan = Chan::new(cap);
        chan.lock().buf = values;
        chan
    }

    /// This channel's id, as [`Paused::channels`](crate::Paused::channels)
    /// lists it.
    #[cfg(feature = "pause")]
    pub fn id(&self) -> ChanId {
        self.lock().id
    }

    /// Tell the pause hook about this channel, once, when a spin first
    /// makes or uses it.
    #[cfg(feature = "pause")]
    fn register(&self) {
        if self.registered.load(Ordering::Acquire) || sched::current_spin().is_none() {
            return;
        }
        if self.registered.swap(true, Ordering::AcqRel) {
            return;
        }
        let ptr = Weak::into_raw(Arc::downgrade(&self.core)) as *const ();
        // SAFETY: `ptr` is a `Weak` of exactly the type these functions read.
        let entry = unsafe { ChanEntry::new(ptr, probe::<T>, alive::<T>, release::<T>) };
        if !pause::register_chan(entry) {
            self.registered.store(false, Ordering::Release);
        }
    }

    fn lock(&self) -> MutexGuard<'_, ChanCore<T, SpinRef>> {
        self.core.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Send `value`, parking the current spin until there is room or a
    /// receiver. Fails if the channel is (or becomes) closed.
    pub fn send(&self, value: T) -> Result<(), SendError<T>> {
        #[cfg(feature = "pause")]
        self.register();
        let me = sched::current_spin();
        let mut core = self.lock();
        match core.send(me, value) {
            SendStep::Done => Ok(()),
            SendStep::DoneWake(receiver) => {
                // Wake only after unlocking, as Go does.
                drop(core);
                sched::wake(receiver);
                Ok(())
            }
            SendStep::Closed(value) => Err(SendError(value)),
            SendStep::WouldBlock(_) => panic!("spinor: blocking channel send outside a spin"),
            SendStep::Park => {
                // Mark ourselves parking while the lock still hides us, so a
                // receiver on another thread cannot resume us too early.
                sched::prepare_park();
                drop(core);
                sched::park();
                let me = me.expect("parked without a spin");
                let result = self.lock().take_send_result(me);
                result
                    .expect("spinor: sender woken without a result")
                    .map_err(SendError)
            }
        }
    }

    /// Receive a value, parking the current spin until one arrives.
    /// Returns `None` once the channel is closed and empty.
    pub fn recv(&self) -> Option<T> {
        #[cfg(feature = "pause")]
        self.register();
        let me = sched::current_spin();
        let mut core = self.lock();
        match core.recv(me) {
            RecvStep::Value(value) => Some(value),
            RecvStep::ValueWake(value, sender) => {
                drop(core);
                sched::wake(sender);
                Some(value)
            }
            RecvStep::Closed => None,
            RecvStep::WouldBlock => panic!("spinor: blocking channel receive outside a spin"),
            RecvStep::Park => {
                sched::prepare_park();
                drop(core);
                sched::park();
                let me = me.expect("parked without a spin");
                let result = self.lock().take_recv_result(me);
                result.expect("spinor: receiver woken without a result")
            }
        }
    }

    /// Close the channel. Waiting receivers get `None`; waiting senders get
    /// their value back in a [`SendError`].
    pub fn close(&self) -> Result<(), CloseError> {
        // Wake only after unlocking, like Go's `closechan`.
        let wake = self.lock().close()?;
        for spin in wake {
            sched::wake(spin);
        }
        Ok(())
    }

    /// Values in the buffer now.
    pub fn len(&self) -> usize {
        self.lock().len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn cap(&self) -> usize {
        self.lock().cap()
    }

    pub fn is_closed(&self) -> bool {
        self.lock().is_closed()
    }

    /// Whether both handles refer to the same channel (Go's `==` on channels).
    pub fn same_channel(&self, other: &Chan<T>) -> bool {
        Arc::ptr_eq(&self.core, &other.core)
    }
}

#[cfg(feature = "pause")]
impl<T: Clone> Chan<T> {
    /// Everything this channel holds, values included: the buffer, waiting
    /// spins, and results already handed to woken spins that have not run
    /// yet (see [`ChanView`](crate::ChanView)). Read it while you hold a
    /// pause ([`pause_all`](crate::pause_all)); at other times it can be
    /// stale as soon as it is returned.
    pub fn view(&self) -> ChanView<T> {
        let core = self.lock();
        ChanView {
            id: core.id,
            cap: core.cap,
            closed: core.closed,
            buffer: core.buf.iter().cloned().collect(),
            senders: core
                .sendq
                .iter()
                .map(|(w, v)| (pause::spin_id(*w), v.clone()))
                .collect(),
            receivers: core.recvq.iter().map(|w| pause::spin_id(*w)).collect(),
            delivered: core
                .recv_ready
                .iter()
                .map(|(w, v)| (pause::spin_id(*w), v.clone()))
                .collect(),
            accepted: core
                .send_ready
                .iter()
                .map(|(w, r)| (pause::spin_id(*w), r.clone()))
                .collect(),
        }
    }
}

// The pause hook's view of a channel, without its value type.
//
// Why upgrading the weak pointer in `probe` is safe: `probe` runs only
// while a pause holds every other spin still. A channel whose values are
// not `Send` cannot be on another thread, so only frozen spins (or the
// pausing spin itself) hold it, and the upgrade is never the last strong
// reference. A channel whose values are `Send` may be dropped by an outside
// thread meanwhile; then the values are dropped on the pausing thread,
// which `Send` allows. A channel whose values borrow something is gone
// (strong count zero) once the borrow ends, so the upgrade fails.

#[cfg(feature = "pause")]
type Core<T> = Mutex<ChanCore<T, SpinRef>>;

#[cfg(feature = "pause")]
unsafe fn probe<T>(ptr: *const ()) -> Option<ChanSnapshot> {
    // SAFETY: `ptr` came from `Weak::into_raw` of a `Weak<Core<T>>`; the
    // `ManuallyDrop` leaves the weak count to `release`.
    let weak = std::mem::ManuallyDrop::new(unsafe { Weak::from_raw(ptr as *const Core<T>) });
    let strong = weak.upgrade()?;
    let snapshot = {
        let core = strong.lock().unwrap_or_else(PoisonError::into_inner);
        ChanSnapshot {
            id: core.id,
            cap: core.cap,
            len: core.buf.len(),
            closed: core.closed,
            senders: core.sendq.iter().map(|(w, _)| *w).collect(),
            receivers: core.recvq.iter().copied().collect(),
        }
    };
    drop(strong);
    Some(snapshot)
}

#[cfg(feature = "pause")]
unsafe fn alive<T>(ptr: *const ()) -> bool {
    // SAFETY: as in `probe`; this reads only the strong count.
    let weak = std::mem::ManuallyDrop::new(unsafe { Weak::from_raw(ptr as *const Core<T>) });
    weak.strong_count() > 0
}

#[cfg(feature = "pause")]
unsafe fn release<T>(ptr: *const ()) {
    // SAFETY: called once per entry; dropping a `Weak` never drops a `T`.
    drop(unsafe { Weak::from_raw(ptr as *const Core<T>) });
}

#[cfg(test)]
mod tests {
    use super::*;

    type Core = ChanCore<&'static str, u32>;

    #[test]
    fn unbuffered_receiver_first_gets_value_handed_over() {
        let mut c = Core::new(0);
        assert_eq!(c.recv(Some(1)), RecvStep::Park);
        assert_eq!(c.send(Some(2), "x"), SendStep::DoneWake(1));
        assert_eq!(c.take_recv_result(1), Some(Some("x")));
        assert_eq!(c.take_recv_result(1), None);
    }

    #[test]
    fn unbuffered_sender_first_parks_until_received() {
        let mut c = Core::new(0);
        assert_eq!(c.send(Some(1), "x"), SendStep::Park);
        assert_eq!(c.recv(Some(2)), RecvStep::ValueWake("x", 1));
        assert_eq!(c.take_send_result(1), Some(Ok(())));
    }

    #[test]
    fn buffered_fills_then_parks_sender() {
        let mut c = Core::new(2);
        assert_eq!(c.send(Some(1), "a"), SendStep::Done);
        assert_eq!(c.send(Some(1), "b"), SendStep::Done);
        assert_eq!(c.send(Some(1), "c"), SendStep::Park);
        assert_eq!(c.len(), 2);
    }

    #[test]
    fn receive_from_full_buffer_moves_parked_senders_value_in() {
        let mut c = Core::new(1);
        assert_eq!(c.send(Some(1), "a"), SendStep::Done);
        assert_eq!(c.send(Some(2), "b"), SendStep::Park);
        assert_eq!(c.recv(Some(3)), RecvStep::ValueWake("a", 2));
        assert_eq!(c.take_send_result(2), Some(Ok(())));
        assert_eq!(c.recv(Some(3)), RecvStep::Value("b"));
    }

    #[test]
    fn close_wakes_receivers_with_none() {
        let mut c = Core::new(0);
        assert_eq!(c.recv(Some(1)), RecvStep::Park);
        assert_eq!(c.recv(Some(2)), RecvStep::Park);
        assert_eq!(c.close(), Ok(vec![1, 2]));
        assert_eq!(c.take_recv_result(1), Some(None));
        assert_eq!(c.take_recv_result(2), Some(None));
    }

    #[test]
    fn close_gives_parked_senders_their_value_back() {
        let mut c = Core::new(0);
        assert_eq!(c.send(Some(1), "x"), SendStep::Park);
        assert_eq!(c.close(), Ok(vec![1]));
        assert_eq!(c.take_send_result(1), Some(Err("x")));
    }

    #[test]
    fn buffer_drains_after_close_then_reports_closed() {
        let mut c = Core::new(2);
        assert_eq!(c.send(Some(1), "a"), SendStep::Done);
        assert!(c.close().is_ok());
        assert_eq!(c.send(Some(1), "b"), SendStep::Closed("b"));
        assert_eq!(c.recv(Some(2)), RecvStep::Value("a"));
        assert_eq!(c.recv(Some(2)), RecvStep::Closed);
    }

    #[test]
    fn callers_outside_a_spin_get_would_block() {
        let mut c = Core::new(0);
        assert_eq!(c.send(None, "x"), SendStep::WouldBlock("x"));
        assert_eq!(c.recv(None), RecvStep::WouldBlock);
    }

    #[test]
    fn closing_twice_is_an_error() {
        let mut c = Core::new(0);
        assert!(c.close().is_ok());
        assert_eq!(c.close(), Err(CloseError));
    }

    #[test]
    fn waiters_are_served_in_fifo_order() {
        let mut c = Core::new(0);
        assert_eq!(c.recv(Some(1)), RecvStep::Park);
        assert_eq!(c.recv(Some(2)), RecvStep::Park);
        assert_eq!(c.send(Some(9), "a"), SendStep::DoneWake(1));
        assert_eq!(c.send(Some(9), "b"), SendStep::DoneWake(2));
    }
}
