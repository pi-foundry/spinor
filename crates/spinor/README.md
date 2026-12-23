<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" type="image/webp" srcset="https://raw.githubusercontent.com/pi-foundry/spinor/wip/assets/logos/spinor-dark.webp">
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/pi-foundry/spinor/wip/assets/logos/spinor-dark.png">
    <source type="image/webp" srcset="https://raw.githubusercontent.com/pi-foundry/spinor/wip/assets/logos/spinor-light.webp">
    <img alt="spinor" src="https://raw.githubusercontent.com/pi-foundry/spinor/wip/assets/logos/spinor-light.png" width="480">
  </picture>
</p>

# spinor

**Go-style goroutines for Rust.** spinor runs many small tasks, called
**spins**, on a pool of worker threads. Each spin has its own stack. Spins
talk to each other over channels, the way goroutines do in Go.

spinor was built by reading Go's runtime
([`src/runtime`](https://github.com/golang/go/tree/master/src/runtime))
and copying its ideas into Rust: the G, M and P model, local run queues,
work stealing, parking, and channels.

spinor is **syntax-agnostic**: its API is plain Rust closures and
channels, so any interpreter or compiler can host spins. The
[Spine](https://crates.io/crates/spine-lang) language is one example.

```toml
[dependencies]
spinor = "0.2"
```

```rust
use std::time::Duration;

spinor::run(|| {
    let ch = spinor::Chan::new(0);         // unbuffered channel
    let tx = ch.clone();
    spinor::spin(move || {                  // like Go's `go`
        spinor::sleep(Duration::from_millis(5));
        tx.send("hello").unwrap();
    });
    assert_eq!(ch.recv(), Some("hello"));
})
.expect("no deadlock");
```

## API

| Call | What it does |
| --- | --- |
| `run(f)`, `run_with(config, f)` | Start `f` as the first spin. Return when every spin has finished, or report a deadlock. |
| `spin(f)` | Start a new spin. |
| `yield_now()`, `sleep(d)` | Give other spins a turn; sleep without blocking the thread. |
| `maybe_yield()` | Yield only when the current spin has used its time slice (10 ms). |
| `Chan<T>`: `send`, `recv`, `close` | Buffered or unbuffered channels. |
| `run_outside(f)` | Run blocking work (a socket, a pipe) on its own thread while the spin waits. |
| `outside_work()` | A guard that tells the deadlock check outside work will wake a spin. |
| `stack_remaining()`, `current()`, `live_spins()`, `workers()` | Facts a host language may need. |
| `Config` | `workers(n)` (like Go's `GOMAXPROCS`), `stack_size`, `time_slice`, `max_free_stacks`. |

### Optional: the pause hook

With `features = ["pause"]` (since 0.2.0), `pause_all()` holds every other
spin still and returns a guard that lists the spins (`spins()`), the
channels (`channels()`) and the run queues (`run_queue()`).
`Chan::view()` reads a channel's values, including ones caught between
spins, and `Chan::from_parts(cap, values)` builds a channel that already
holds values.
The hook does not save a spin: a native stack cannot become data. It gives
a host that keeps its own spin state as data the rest of the picture. Off by
default, and without it nothing changes.

## Limits

- **x86-64 and ARM64, on Unix:** Linux and macOS, Apple silicon
  included. Only the stack switch (`src/arch/`) and stack memory
  (`src/stack.rs`) are tied to the platform; the repository README
  explains how to add one.
- **Fixed-size stacks** (256 KiB by default, backed lazily by the OS).
  `stack_remaining()` lets a host stop deep recursion cleanly.
- **No forced preemption.** Call `maybe_yield()` in long loops.
- **No `select`** across several channels yet.
- Inside a spin, do not hold a mutex guard or a thread-local value across
  a call that can switch: the spin may continue on another thread.

The [repository](https://github.com/pi-foundry/spinor) has the design
notes, a guide for embedding spinor in your own language, and benchmarks.

## License

MIT License - Copyright (c) 2026 Antonio Ognio

Made with ❤ from 🇵🇪. El Perú es clave 🔑.
