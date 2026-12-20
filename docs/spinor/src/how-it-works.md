# How it works

- **Spins and stacks.** Each spin gets its own stack: a memory region
  reserved with `mmap`, with a guard page below it. The operating system
  only uses real memory for the pages a spin touches.
- **Switching.** About ten lines of assembly save six registers, swap the
  stack pointer, and jump. This mirrors Go's `mcall` and `gogo`.
- **Worker threads.** One thread per CPU by default. Each has its own run
  queue and a `runnext` slot. There is also a global queue. An idle worker
  steals half of a busy worker's queue, as in Go.
- **Parking.** A spin that waits on a channel or a timer leaves its thread
  free. A short handshake makes sure no spin can ever run on two threads at
  once.
- **Deadlocks.** When every worker is idle, nothing is queued, no timer
  is set and no outside work is pending, `run` reports a deadlock.
- **Blocking work.** `run_outside(f)` runs `f` on a helper thread while
  the spin waits, so a slow socket does not hold a worker. Go uses its
  netpoller for this.

The next two pages go deeper: [Inside spinor](references/internals.md)
walks through the source files, and [Go's runtime, mapped](design.md)
pairs each part with the Go function it comes from.
