---
name: spinor-integration-guide
description: Explains how the spinor runtime (Go-style goroutines, called spins, for Rust) works inside, and how to embed it in a Rust program, an interpreter or a compiler for your own language. Use when adding spins or channels to a language or app with spinor, mapping a `go`/`spawn`/channel construct onto spinor, debugging deadlocks, hangs or crashes in spinor code, or changing spinor's scheduler, stacks or channels.
license: MIT
metadata:
  repository: https://github.com/pi-foundry/spinor
  crate-version: "0.1.0"
---

# spinor: internals and embedding

spinor runs many small tasks, **spins**, on a pool of worker threads, the
way Go runs goroutines. Each spin has its own stack. Spins block cheaply on
channels and timers: the thread moves on to another spin.

spinor is **syntax-agnostic**. It knows nothing about any language. Its
API is plain Rust closures, `Chan<T>` for any `T: Send`, and a few
scheduling calls. Spine (`crates/spine`) is one host; yours can be another.

## Add it

spinor lives in the `crates/spinor` folder of
https://github.com/pi-foundry/spinor (no other dependency than `libc`).
Until it is on crates.io, depend on Git:

```toml
[dependencies]
spinor = { git = "https://github.com/pi-foundry/spinor", branch = "wip" }
```

Once released: `spinor = "0.1"`.

Platform: **x86-64 and ARM64 on Unix** (Linux, macOS incl. Apple silicon). Other CPUs and Windows fail to compile with a
clear message. Rust 1.88 or newer.

<!-- ANCHOR: api -->
## The whole API

| Item | Purpose |
| --- | --- |
| `run(f)` / `run_with(Config, f)` | Start `f` as the first spin on worker threads; return `Ok(())` when **every** spin has finished. The calling thread becomes worker 0. |
| `spin(f) -> SpinId` | Start a spin (Go's `go`). Must be called inside a spin. |
| `yield_now()` | Let other spins run (Go's `runtime.Gosched`). |
| `maybe_yield()` | Yield only if this spin has run for its time slice (default 10 ms). Cheap: call it at every loop back-edge. |
| `sleep(Duration)` | Park this spin on a timer; the thread keeps working. |
| `Chan<T>::new(cap)` | Channel, `0` = unbuffered. `send(v) -> Result<(), SendError<T>>`, `recv() -> Option<T>` (`None` = closed and empty), `close() -> Result<(), CloseError>`, plus `len`, `cap`, `is_empty`, `is_closed`, `same_channel`. Clones share one channel. |
| `run_outside(f) -> T` | Run blocking work `f` (a socket, a pipe, a slow disk) on a new OS thread while this spin is parked; the worker keeps running other spins. A panic in `f` continues in the caller. Outside a spin, `f` just runs. |
| `outside_work() -> OutsideWork` | A guard: while it lives, a run with every spin parked and no timer is **not** a deadlock, because outside work will wake a spin. Wake the spin (a buffered `send`) before dropping it. `run_outside` uses it. |
| `stack_remaining() -> Option<usize>` | Bytes left on this spin's stack. |
| `current() -> Option<SpinId>`, `live_spins()`, `workers()` | Facts for diagnostics. |
| `Config` | Builder: `workers(n)` (Go's `GOMAXPROCS`, default = CPUs), `stack_size(bytes)` (default 256 KiB), `time_slice(d)` (default 10 ms), `max_free_stacks(n)` (default 65,536). |
| `RunError` | `Deadlock { blocked }`, `Nested` (run inside run), `Stack(io::Error)`. |

There is no `select`, no `try_send`/`try_recv`, no join handle, no mutex
or wait group. Build those on `Chan` (a wait group is a channel that each
spin sends one value on, received N times).

With the optional Cargo feature `pause` (since 0.2.0), `pause_all()` holds
every other spin still and returns a `Paused` guard with `spins()`,
`channels()` and `run_queue()`; `Chan::view()`, `Chan::from_parts(cap,
values)` and `Chan::id()` come with it. See "The pause hook" in the guide.

<!-- ANCHOR_END: api -->

<!-- ANCHOR: embedding -->
## Embedding recipe

This is how a host language maps its constructs. Spine does exactly this
in `crates/spine/src/interp.rs`; see
[references/spine-walkthrough.md](references/spine-walkthrough.md). A
complete, compiled host program that uses every step is in
[references/minimal-host.md](references/minimal-host.md).

1. **Program entry.** Wrap the program's `main` in `run_with`, so the
   first user code already runs inside a spin:

   ```rust
   let config = spinor::Config::default().stack_size(8 << 20).workers(n);
   let result = spinor::run_with(config, move || interp.call_main());
   ```

2. **Values.** Whatever crosses a spin boundary must be `Send + 'static`.
   Use `Arc` for shared immutable data, never `Rc`/`RefCell`. Make the
   language's channel value hold a `spinor::Chan<Value>` (clone = same
   channel, which is what languages expect).

3. **`go f(args)` / `spawn`.** Evaluate the arguments in the parent, move
   them into the closure, and call `spinor::spin`:

   ```rust
   let args = eval_args(&call.args)?;          // copied in the parent, like Go
   let me = interp.clone();                    // cheap: an Arc inside
   spinor::spin(move || me.run_function(&name, args));
   ```

4. **Blocking operations.** Send, receive, close and sleep call straight
   into `Chan` and `spinor::sleep`. Turn `SendError` and `CloseError` into
   your language's errors (Go panics; spinor returns errors so you choose).
   For Go's "receive from a closed channel gives the zero value", map
   `None` to your zero value.

5. **Safe points.** spinor has **no forced preemption**. A spin that never
   calls spinor keeps its thread forever, and if every thread is taken,
   other spins starve. Call `spinor::maybe_yield()` at loop back-edges
   and at function entry. Spine calls it after every `while` iteration and
   at the start of every call.

6. **Stack depth.** Stacks do not grow. At each call in an interpreter (or
   each function prologue in generated code), check
   `spinor::stack_remaining()` against a reserve (Spine uses 128 KiB of an
   8 MiB stack) and raise a clean "stack overflow" error before the guard
   page is hit. Hitting the guard page kills the process with SIGSEGV.

7. **Errors out of a spin.** A panic in any spin stops the runtime and is
   re-raised from `run`. To carry a language error, panic with a typed
   payload and downcast it after `run`:

   ```rust
   // inside the spin
   if let Err(e) = result { std::panic::resume_unwind(Box::new(e)); }
   // around run
   match std::panic::catch_unwind(AssertUnwindSafe(|| spinor::run_with(config, main))) {
       Ok(Ok(())) => Ok(()),
       Ok(Err(spinor::RunError::Deadlock { blocked })) => Err(MyError::Deadlock(blocked)),
       Ok(Err(other)) => Err(MyError::Runtime(other.to_string())),
       Err(payload) => match payload.downcast::<LangError>() {
           Ok(e) => Err(MyError::Lang(*e)),
           Err(p) => std::panic::resume_unwind(p),   // a real bug: keep unwinding
       },
   }
   ```

   `resume_unwind` skips the panic hook, so nothing extra is printed.

8. **Output.** Spins run on several threads. Share one writer, for
   example `Arc<Mutex<dyn Write + Send>>`, and write whole lines while
   holding the lock (take and drop the lock without switching, see rules).

9. **Program end.** `run` returns when every spin is done; it does not
   stop when `main` returns. If your language must exit when `main`
   returns (Go's rule), have `main` call `std::process::exit` after it
   flushes output.

## Rules that prevent crashes and hangs

- **Never hold a `std::sync::Mutex` guard, a `RefCell` borrow or a
  thread-local reference across a call that can switch**: `yield_now`,
  `maybe_yield`, `sleep`, `Chan::send`, `Chan::recv`. The spin may resume
  on another thread. And while a parked spin holds a lock, every other
  spin that asks for that lock blocks its whole worker thread.
- Blocking OS calls (file reads, `std::thread::sleep`, a blocking socket)
  block the **thread**, not just the spin. Wrap ones that can wait long in
  `run_outside(|| ...)`, which moves them to a helper thread (a simple
  stand-in for Go's netpoller and syscall handoff). Spine's sockets and
  HTTP do this; its file calls stay on the worker.
- `Chan::send`/`recv` that would wait, called **outside a spin** (on a
  plain thread), panic. A thread outside the runtime may still `send` when
  a spin is waiting to receive or the buffer has room, and that wakes the
  receiving spin (tested in `a_thread_outside_the_runtime_can_wake_a_spin`).
- `spin()` outside a spin panics. `run` inside a spin returns
  `RunError::Nested`.
- Use `workers(1)` in tests: the order of execution is then fully
  deterministic. Run the same tests again with several workers.
- **Deadlock** is reported when every worker is idle, no spin is
  runnable and no timer is pending: `all spins are asleep - deadlock!`.
  The check cannot see threads outside the runtime on its own. If a spin
  waits for an outside thread, hold an `outside_work()` guard until that
  thread has woken it (`run_outside` does this for you), or the run ends
  as a deadlock.
- About 32,000 spins can be alive at once on a default Linux setup (each
  stack is two memory mappings; `vm.max_map_count` is 65,530). Stacks are
  lazy: 10,000 live spins with 8 MiB stacks used about 48 MiB.

## Compiled languages

The API is the same for generated code: compile a `go` statement to a call
into a small Rust shim that boxes the target function and its arguments
into a closure for `spinor::spin`. There is no C ABI yet; add
`extern "C"` wrappers in your host crate if your compiler emits C or LLVM
IR. Insert the safe-point and stack checks from steps 5 and 6 in function
prologues and loop back-edges, as Go's compiler does.

<!-- ANCHOR_END: embedding -->

## Changing spinor itself

Read [references/internals.md](references/internals.md) first. Then:

```sh
cargo test -p spinor                       # unit + integration + doc tests
cargo test -p spinor -- --ignored          # timing test, run alone
cargo clippy --workspace --all-targets
cargo run --release -p spinor --example parallel   # benchmark
```

`docs/DESIGN.md` maps every part of spinor to the Go runtime function it
comes from, with the reasons for each decision.
