# Performance and limits

## Measured results

Release build, on the test machine described below:

| Test | 1 worker | 4 workers |
| --- | --- | --- |
| 8 CPU-bound spins (`spinor` example) | 65.6 ms | 17.0 ms (3.9x faster) |
| `parallel.spn`, 8 spins of Spine arithmetic | 0.470 s | 0.132 s (3.6x faster) |
| 20,000 tiny spins sending to one receiver | 144 ms | 201 ms (slower) |
| `many.spn`, 10,000 spins alive at once | 0.14 s, 48 MiB | 0.25 s, 48 MiB |

Spread-out work gets faster with more workers. Work that funnels into a
single spin does not: the threads mostly hand it back and forth.

These first numbers come from the cloud machine that Claude Duet worked
in, in late December 2026, when spinor was written: 4 virtual cores of an
Intel Xeon at 2.30 GHz (AVX2, AVX-512) under KVM, 15 GB of memory, Ubuntu
24.04.5 LTS with Linux 6.18, and Rust 1.97.0. It is a shared virtual
machine, so read the numbers as a rough guide.

## Limits

- **x86-64 and ARM64, on Unix** (Linux and macOS). See
  [Platforms](#platforms) below.
- **Fixed-size stacks.** Go grows stacks by copying them. Rust cannot do
  that, because it has no record of where pointers into a stack live. Each
  spin gets a fixed reservation (256 KiB by default), and
  `stack_remaining()` lets a host stop deep recursion cleanly.
- **No forced preemption.** A spin that loops without calling spinor keeps
  its thread. Hosts call `maybe_yield()` in every loop.
- **No `select`** across several channels yet.
- **No netpoller.** `run_outside` starts one OS thread per blocking call.
  That is simple and fine for toy servers, but thousands of slow clients
  mean thousands of threads; Go multiplexes them with epoll instead.
- About 32,000 spins can be alive at once on a default Linux setup, because
  each stack uses two memory mappings.
- Inside a spin, do not hold a mutex guard or a thread-local value across a
  call that can switch: the spin may continue on another thread.

## Platforms

spinor runs on two CPU families, x86-64 and ARM64 (AArch64), on Unix
systems:

| Platform | Rust target | How it is tested |
| --- | --- | --- |
| Linux, x86-64 | `x86_64-unknown-linux-gnu` | Developed here; CI on GitHub |
| Linux, ARM64 (AWS Graviton, Raspberry Pi 4 and 5) | `aarch64-unknown-linux-gnu` | Every test passed under the QEMU emulator; CI on GitHub's ARM64 machines |
| macOS, Apple silicon | `aarch64-apple-darwin` | spinor compiles for it here; CI on GitHub's M1 machines |
| macOS, Intel | `x86_64-apple-darwin` | CI on GitHub's Intel machines |

The BSDs use the same calling conventions and should work, untested.
Other CPUs, and Windows, are refused at build time with a clear error.

### What ties spinor to a platform

Almost all of spinor is plain, portable Rust: the scheduler, the run
queues, work stealing, channels, timers and the deadlock check. Only two
small parts depend on the machine.

1. **The stack switch, in `src/arch/`.** Moving a thread from one spin to
   another means saving some CPU registers, changing the stack pointer
   and restoring the registers of the other spin. That cannot be written
   in Rust; it takes about 20 lines of assembly per CPU. Which registers
   must be saved, and how a stack must be aligned, are set by the CPU and
   its calling convention (the "ABI"). `x86_64.rs` follows the x86-64
   System V ABI (six registers); `aarch64.rs` follows ARM's AAPCS64
   (twenty: `x19`..`x30` and `d8`..`d15`, with the return address in
   `x30` rather than on the stack). `src/arch/mod.rs` picks the file for
   the target CPU.
2. **Stack memory, in `src/stack.rs`.** Each spin's stack is reserved with
   the Unix call `mmap`, and its lowest page is made inaccessible with
   `mprotect`, so a stack overflow crashes cleanly instead of overwriting
   memory. These calls come from the `libc` crate, spinor's only
   dependency. The page size comes from the system, so Apple silicon's
   16 KiB pages work as Linux's 4 KiB ones do. Windows has no `mmap`.

### Adding a new platform

For a new CPU, such as RISC-V 64:

- **Write `src/arch/<cpu>.rs`** with the same two functions. `switch`
  saves the callee-saved registers, stores the stack pointer, loads the
  other one and restores its registers. `init_stack` builds the first
  frame of a new spin, so the first switch lands in a small trampoline
  that calls the spin's entry function. `aarch64.rs` is the closer model
  for a CPU that returns through a link register.
- **Keep the stack aligned** as the ABI asks (16 bytes on x86-64, ARM64
  and RISC-V) at the moment the trampoline calls the entry function.
- **Add the file to `src/arch/mod.rs`** under its own `#[cfg(target_arch)]`.
- **Test on real hardware or an emulator** (QEMU). The existing tests
  cover switching, channels, timers, work stealing and deep recursion, so
  they exercise every path of the new file. Add the target to
  `.github/workflows/ci.yml`.

For Windows, the work is larger:

- **A different ABI.** Windows x86-64 also treats `rdi`, `rsi` and
  `xmm6`..`xmm15` as callee-saved, and passes arguments in `rcx` and
  `rdx`, so it needs its own `switch` and `init_stack`.
- **Stack bounds in the thread block.** Windows records the current
  stack's low and high limits in the thread information block, and
  its stack checks and exception handling use them. The
  switch must swap those fields too, or Windows may stop the program.
- **Stack memory.** `VirtualAlloc` and `VirtualProtect` (or a
  `PAGE_GUARD` page) replace `mmap` and `mprotect` in `src/stack.rs`.

A different Unix on a supported CPU needs little or nothing: only the
`mmap` flags in `src/stack.rs` may change.

Nothing above the two files needs to change. The Spine language and its
standard library are portable Rust too (they use tokio, reqwest, axum and
other cross-platform crates), so they follow spinor to any platform it
supports.

