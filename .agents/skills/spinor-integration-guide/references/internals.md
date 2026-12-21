# spinor internals

How spinor works, file by file, with the Go runtime code each part comes
from. Read this before you change the scheduler, stacks or channels.
`docs/DESIGN.md` has the full Go-to-spinor table and the reasons behind
each decision.

## Files

| File | Role | Pure? |
| --- | --- | --- |
| `src/lib.rs` | Public re-exports. | yes |
| `src/runq.rs` | `RunQueue`: a deque plus a `runnext` slot, `steal_half`. | yes |
| `src/timers.rs` | `Timers`: a min-heap of deadlines. | yes |
| `src/chan.rs` | `ChanCore` (the channel state machine) and `Chan` (the shared handle). | core yes, `Chan` no |
| `src/stack.rs` | `Stack` (mmap with a guard page) and `StackPool`. | no |
| `src/arch/x86_64.rs`, `src/arch/aarch64.rs` | `switch`, `trampoline`, `init_stack`: the only assembly, one file per CPU. | no |
| `src/sched.rs` | Workers, spins, parking, `run`, the public scheduling calls. | no |

The pure parts have unit tests next to them. Integration tests are in
`tests/runtime.rs`.

## The objects

- **Spin** (Go's G): id, saved stack pointer `sp`, `stack_lo`, its
  `Stack`, the entry closure, an atomic `state`, and an `Arc<Shared>`.
  Heap-allocated. A `SpinRef` is a raw pointer to it. Whoever holds the
  `SpinRef` in a run queue, a channel's wait queue or the timer heap owns
  the right to run or wake it.
- **Worker** (Go's M plus P): one OS thread, its local `RunQueue`, a
  small stack cache, the saved scheduler stack pointer, the current spin
  and why it stopped. It lives in a thread-local and is re-read after
  every switch, because a spin may resume on another thread.
- **Shared**: the global queue, every worker's local queue (each behind a
  `Mutex`), the timer heap, the shared stack pool, counters (`runnable`,
  `live`, `idle_count`, `spinning`), the idle condition variable, the
  shutdown flag and the outcome.

## Switching (Go's `mcall` and `gogo`)

`arch::switch(save_sp, load_sp)` pushes the six callee-saved registers
(rbx, rbp, r12 to r15), stores rsp into `*save_sp`, loads rsp from
`load_sp`, pops the six registers of the other side and returns into it.
One routine serves both directions.

A spin never switches straight to another spin. It switches to its
worker's **scheduler loop**, which runs on the thread's own stack like
Go's `g0`, and leaves a reason: `Stop::Yield`, `Stop::Park` or
`Stop::Exit`. `run_spin` then acts on the reason from the scheduler stack
(Go's `gosched_m`, `park_m`, `goexit0`) and picks the next spin.

A new stack is laid out by `init_stack` so that the first switch "returns"
into `trampoline`, which calls `spin_entry(arg)` with the spin pointer
(Go's `gostartcall` plus the fake `goexit` frame). `spin_entry` runs the
closure inside `catch_unwind`, so a panic never unwinds through
assembly, then switches away with `Stop::Exit`.

## Finding work (Go's `findRunnable`)

`find_work`, in order:

1. Fire due timers (if another worker is firing them, skip).
2. Every 61st round, take one spin from the global queue (fairness).
3. Pop the local queue (`runnext` first).
4. Take a batch from the global queue: a fair share, at most 128.
5. Steal half of another worker's queue, starting at a random victim;
   the second round may also take its `runnext`.

If that finds nothing, `search` spins briefly (64 rounds) watching the
`runnable` counter, then `idle` sleeps on the condition variable, with a
timeout at the next timer deadline. `wake_one` skips the notify when a
worker is already spinning, as Go's `wakep` does.

New spins go to the spawning worker's `runnext` (like `go f()`); the old
`runnext` moves to the back. `yield_now` puts the spin at the back of the
local queue (Go uses the global queue).

## Parking without `unlockf`

Go parks by switching to `g0` and releasing the channel lock there
(`park_m` calls `unlockf`). spinor uses a state handshake instead:

1. Under the channel lock, the spin joins the wait queue and calls
   `prepare_park()`: state `PARKING`.
2. It releases the lock and calls `park()`: switch to the scheduler with
   `Stop::Park`.
3. On the scheduler stack, `run_spin` tries `PARKING -> PARKED`.
4. A waker calls `wake(spin)`: `PARKED -> RUNNABLE` and push to the waking
   worker's `runnext` (Go's `goready`), or, if it is still `PARKING`,
   `PARKING -> NOTIFIED` and nothing else.
5. If step 3 finds `NOTIFIED`, the worker requeues the spin itself.

So a spin is never resumed while it is still on its own stack, and never
on two threads at once. States: `RUNNABLE`, `RUNNING`, `PARKING`,
`PARKED`, `NOTIFIED`. `prepare_park`, `park` and `wake` are `pub(crate)`:
hosts block only through `Chan` and `sleep`.

## Channels (Go's `hchan`)

`ChanCore<T, W>` is the pure state machine: a ring buffer, a queue of
waiting senders with their values, a queue of waiting receivers, and
`closed`. `send(me, v)` returns `Done`, `DoneWake(w)`, `Park`,
`WouldBlock(v)` or `Closed(v)`; `recv(me)` is symmetric. `close`
returns every waiter to wake. Results for woken waiters are stored in the
core and taken with `take_recv_result` / `take_send_result` after waking.

`Chan<T>` is `Arc<Mutex<ChanCore<T, SpinRef>>>`. It calls `prepare_park`
under the lock, drops the lock, then parks, and wakes other spins only
after unlocking. `me = None` (outside a spin) turns a would-be wait into
a panic.

Unlike Go: send on a closed channel returns `SendError(value)` and a
second close returns `CloseError` instead of panicking.

## Stacks

Each stack is an `mmap` region with a `PROT_NONE` guard page below it
(`MAP_NORESERVE | MAP_STACK` on Linux). The OS backs only touched pages.
There is no growth: Go copies stacks using compiler stack maps, and Rust
has none. `stack_remaining()` lets hosts stop deep recursion cleanly.

Finished stacks go to a 32-stack per-worker cache, then to a shared pool
of up to `max_free_stacks` (65,536). Everything is unmapped when `run`
returns, because unmapping while worker threads run makes every CPU flush
its address cache (20,000 short spins: 750 ms with a small pool, 200 ms
with the big one, on 4 workers).

## Time slices and timers

`maybe_yield` reads the clock every 64 calls and yields once the spin has
run for `time_slice` (10 ms, Go's `forcePreemptNS`). It is a cooperative
stand-in for Go's `sysmon`, which preempts by poisoning `stackguard0` or
by sending SIGURG.

`sleep` puts the spin in the shared timer heap and parks it. Any worker
that looks for work fires due timers.

## Ending a run

- `live` counts spins that have started and not finished. When the last
  one exits, the run finishes.
- When every worker is idle, nothing is runnable and no timer is set,
  the last worker to go idle declares `Deadlock(live)` (Go's
  `checkdead`).
- A panic in a spin is stored as the outcome, stops the workers, and is
  raised again from `run` with `resume_unwind`.
- Spins still queued when the run stops are freed, and pooled stacks are
  unmapped.

## Known gaps (good next steps)

- Windows and RISC-V `switch` and `init_stack` (x86-64 and ARM64 exist).
- `select` over several channels.
- Lock-free local run queues (each is a `Mutex` today).
- Syscall handoff: a spin in a blocking OS call holds its worker.
- A C ABI for hosts that are not written in Rust.
