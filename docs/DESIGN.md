# Design notes

The full study of Go's runtime and the reasoning behind these choices is in
the Claude Doc "How Go runs goroutines, and the spinor design". This file
keeps the decisions next to the code.

## The boundary

spinor is syntax-agnostic. Its public API is closures, channels of any
`T: Send`, and a few scheduling calls. It has no dependency on Spine and no
Spine types. Spine (`crates/spine`) is one host of it. A C ABI for non-Rust
hosts is a possible later step, not built.

## Mapping Go to spinor

| Go (`src/runtime`) | spinor |
| --- | --- |
| G (`runtime2.go`) | `Spin` in `sched.rs` |
| M (thread) + P (`runq`, `runnext`) | `Worker` thread + its `RunQueue` in `Shared::locals` |
| `sched.runq` (global queue) | `Shared::global` |
| `GOMAXPROCS` | `Config::workers` |
| `g0` runs `schedule()` | each worker's loop runs on its thread's own stack |
| `mcall` / `gogo` (`asm_amd64.s`) | `arch::switch` (one routine, both directions) |
| `gostartcall` + `goexit` frame | `arch::init_stack` + `trampoline` + `spin_entry` |
| `findRunnable` | `find_work`: timers, global every 61st round, local, global batch, steal half |
| spinning Ms, `wakep` | `search` (spin briefly) and `Shared::wake_one` |
| `stopm` | `idle`: sleep on a condition variable |
| `gopark` / `park_m` + `unlockf` | `prepare_park` (under the lock) + `park`; `PARKING`/`NOTIFIED` handshake |
| `goready` / `ready` | `wake()` (into the waking worker's `runnext`) |
| `Gosched` / `goschedImpl` | `yield_now()` (back of the local queue; Go uses the global queue) |
| `goexit0` + `gFree` | `Stop::Exit` + per-worker and shared `StackPool` |
| per-P timers, `time.Sleep` | one shared `Timers` heap; idle workers sleep until the next deadline |
| `stackguard0` check, `morestack` | `stack_remaining()` (no growth: callers fail cleanly) |
| `sysmon` + `preemptone` | `maybe_yield()` at safe points, 10 ms slice |
| `hchan`, `chansend`, `chanrecv`, `closechan` | `ChanCore` (pure) + `Chan` (`Arc<Mutex<..>>`) in `chan.rs` |
| `checkdead` | `RunError::Deadlock`, decided when every worker is idle |

## Decisions

1. **Hand-written switch over a crate.** Two naked functions mirror `mcall`
   and `gogo`; the point of the project is to see them. `corosensei` is the
   fallback if we need more CPUs quickly.
2. **Fixed stacks.** Go copies stacks and fixes pointers with compiler stack
   maps. Rust has none, so stacks are large lazy reservations with a guard
   page. Spine reserves 8 MiB per spin; 10,000 live spins used about 48 MiB.
3. **One scheduler, any number of workers.** There is no separate
   single-threaded scheduler. `workers(1)` runs the same code with a fixed
   order, which the tests use.
4. **Parking handshake instead of `unlockf`.** Go releases a channel's lock
   on `g0` after the goroutine is off its stack. We mark the spin `PARKING`
   under the lock, release it, then switch. A waker that sees `PARKING`
   sets `NOTIFIED` and the switching worker requeues the spin. A spin can
   never run on two threads at once.
5. **Locks, not lock-free rings.** Each run queue is a `Mutex`. Go's local
   queues are lock-free rings. Simpler; good enough for now.
6. **Big stack pool.** Unmapping a stack while worker threads run makes
   every CPU flush its address cache. With the pool capped at 1,024 stacks
   per worker, 20,000 short spins took 750 ms on 4 workers; with a shared
   pool of up to 65,536 stacks, 200 ms.
7. **Wait for all spins.** `run` returns when every spin is done. Go exits
   when `main` returns.
8. **Errors, not panics, for channels.** `send` on a closed channel returns
   `SendError(value)`, and a second `close` returns `CloseError`. Spine
   turns them into runtime errors.
9. **Functional core.** The run queue, timer heap and channel state machine
   are plain data structures with unit tests. Only `sched.rs`, `stack.rs`
   and `arch/` touch threads, memory maps and registers.
10. **Panics.** Each spin's entry runs in `catch_unwind`. A panic never
    unwinds through the assembly; it is raised again from `run`.
