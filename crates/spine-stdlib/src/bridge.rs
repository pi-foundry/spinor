//! The bridge between spins and the network.
//!
//! spinor schedules spins; it does not poll sockets. The network code runs
//! on a small tokio runtime instead, shared by the whole process: two
//! threads by default (`SPINE_IO_THREADS` changes it), plus tokio's
//! blocking pool, capped at 16 threads, for file reads by the static file
//! server. A connection costs a tokio task, not a thread.
//!
//! A spin that needs a network result calls [`wait`]: the future runs as a
//! tokio task, and the spin parks on a one-value spinor channel until the
//! task sends the result. Meanwhile the spin's worker thread runs other
//! spins, and an [`spinor::outside_work`] guard tells spinor's deadlock
//! check that a wake-up is still coming. So spinor never schedules I/O it
//! does not own; it only parks and wakes spins.
//!
//! The other direction, a stream of values from tokio to a Spine channel
//! (new connections, requests, WebSocket messages), goes through `pump`:
//! a spin that waits on a bounded tokio channel and sends each value on,
//! so a slow program slows the network side down instead of queueing
//! without limit.
//!
//! A custom host's bindings may use [`runtime`] and [`wait`] too, for a
//! crate built on tokio.

use std::future::Future;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use spine::value::Value;
use spinor::Chan;
use tokio::runtime::{Builder, Runtime};
use tokio::sync::{Mutex, mpsc};

static RUNTIME: OnceLock<Runtime> = OnceLock::new();

/// The process's I/O runtime, started on first use.
pub fn runtime() -> &'static Runtime {
    RUNTIME.get_or_init(|| {
        let threads = std::env::var("SPINE_IO_THREADS")
            .ok()
            .and_then(|n| n.parse().ok())
            .filter(|n| *n > 0)
            .unwrap_or(2);
        // TLS in this process uses aws-lc-rs, rustls's default, which
        // also offers post-quantum key exchange.
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        Builder::new_multi_thread()
            .worker_threads(threads)
            .max_blocking_threads(16)
            .thread_name("spine-io")
            .enable_all()
            .build()
            .expect("spine: cannot start the I/O runtime")
    })
}

/// Run `fut` on the I/O runtime and park the current spin until it is
/// done. Outside a spin (a plain thread), block the thread instead.
///
/// A panic in `fut` continues in the caller, where the interpreter turns
/// it into an `Error` the program can catch.
pub fn wait<T, F>(fut: F) -> T
where
    T: Send + 'static,
    F: Future<Output = T> + Send + 'static,
{
    let rt = runtime();
    if spinor::current().is_none() {
        return rt.block_on(fut);
    }
    let guard = spinor::outside_work();
    let done: Chan<std::thread::Result<T>> = Chan::new(1);
    let tx = done.clone();
    let task = rt.spawn(fut);
    rt.spawn(async move {
        let result = task.await.map_err(|e| match e.try_into_panic() {
            Ok(payload) => payload,
            Err(e) => Box::new(format!("network task stopped: {e}")) as Box<_>,
        });
        // The buffer has room for the one value, so this never waits, and
        // it is sent before the guard goes, as `outside_work` asks.
        let _ = tx.send(result);
        drop(guard);
    });
    match done
        .recv()
        .expect("spine: a network task ended without a result")
    {
        Ok(value) => value,
        Err(payload) => std::panic::resume_unwind(payload),
    }
}

/// Like [`wait`], but give up after `timeout` (none if zero) with `None`.
pub fn wait_timeout<T, F>(timeout: Duration, fut: F) -> Option<T>
where
    T: Send + 'static,
    F: Future<Output = T> + Send + 'static,
{
    if timeout.is_zero() {
        return Some(wait(fut));
    }
    wait(async move { tokio::time::timeout(timeout, fut).await.ok() })
}

/// The receiving end of a bounded tokio channel, shared so a spin can
/// wait on it again and again through [`wait`].
pub(crate) type Source<T> = Arc<Mutex<mpsc::Receiver<T>>>;

/// Wait for the next value from `source`, or `None` once every sender is
/// gone.
pub(crate) fn next<T: Send + 'static>(source: &Source<T>) -> Option<T> {
    let source = Arc::clone(source);
    wait(async move { source.lock().await.recv().await })
}

/// Start a spin that moves every value from `source` to `out`, made into
/// a Spine value by `make`. When `source` ends, `out` is closed. When the
/// program closes `out`, the spin stops and drops `source`, which tells
/// the network side to stop too.
pub(crate) fn pump<T, M>(source: Source<T>, out: Chan<Value>, make: M)
where
    T: Send + 'static,
    M: Fn(T) -> Value + Send + 'static,
{
    spinor::spin(move || {
        while let Some(item) = next(&source) {
            if out.send(make(item)).is_err() {
                return; // the program closed the channel
            }
        }
        let _ = out.close();
    });
}

/// Resolves once the program has closed `chan`. The network side selects
/// on it to notice that the program wants no more values, since closing a
/// spinor channel wakes no tokio task.
pub(crate) async fn closed(chan: Chan<Value>) {
    let mut tick = tokio::time::interval(Duration::from_millis(50));
    loop {
        tick.tick().await;
        if chan.is_closed() {
            return;
        }
    }
}
