# Design notes

The full study of Go's runtime and the reasoning behind these choices is in
the Claude Doc "How Go runs goroutines, and the spinor design". This file
keeps the decisions next to the code.

## Mapping Go to spinor

| Go (`src/runtime`) | spinor |
| --- | --- |
| G (`runtime2.go`) | `Spin` in `sched.rs` |
| M + P | one `Runtime` per thread |
| `g0` runs `schedule()` | `schedule()` runs on the thread's own stack |
| `mcall` / `gogo` (`asm_amd64.s`) | `arch::switch` (one routine, both directions) |
| `gostartcall` + `goexit` frame | `arch::init_stack` + `trampoline` + `spin_entry` |
| `runqput(.., next=true)`, `runnext` | `RunQueue::push_next` in `runq.rs` |
| `gopark` / `park_m` | `park()` + `Stop::Park` handled on the scheduler stack |
| `goready` / `ready` | `ready()` (into `runnext`) |
| `Gosched` / `goschedImpl` | `yield_now()` (back of the queue) |
| `goexit0` + `gFree` | `Stop::Exit` + `StackPool` |
| per-P timers, `time.Sleep` | `Timers` heap; the thread sleeps until the next deadline |
| `stackguard0` check, `morestack` | `stack_remaining()` (no growth: callers fail cleanly) |
| `sysmon` + `preemptone` | `maybe_yield()` at safe points, 10 ms slice |
| `hchan`, `chansend`, `chanrecv`, `closechan` | `ChanCore` (pure) + `Chan` (shell) in `chan.rs` |
| `checkdead` | `RunError::Deadlock` |

## Decisions

1. **Hand-written switch over a crate.** Two naked functions mirror `mcall`
   and `gogo`; the point of the project is to see them. `corosensei` is the
   fallback if we need more CPUs quickly.
2. **Fixed stacks.** Go copies stacks and fixes pointers with compiler stack
   maps. Rust has none, so stacks are large lazy reservations with a guard
   page. The toy language reserves 8 MiB per spin; 10,000 live spins used
   about 48 MiB of RAM in a release build.
3. **Wait for all spins.** `run` returns when every spin is done. Go exits
   when `main` returns. Easy to change later.
4. **Errors, not panics, for channels.** `send` on a closed channel returns
   `SendError(value)`, and a second `close` returns `CloseError`. The toy
   language turns them into runtime errors.
5. **Functional core.** The run queue, timer heap and channel state machine
   are plain data structures with unit tests. Only `sched.rs`, `stack.rs`
   and `arch/` touch memory maps and registers.
6. **Panics.** Each spin's entry runs in `catch_unwind`. A panic never
   unwinds through the assembly; it is raised again from `run`.
