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

- **x86-64 only** for now (Linux and macOS). ARM64 is the next step.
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
