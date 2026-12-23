<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" type="image/webp" srcset="assets/logos/spinor-dark.webp">
    <source media="(prefers-color-scheme: dark)" srcset="assets/logos/spinor-dark.png">
    <source type="image/webp" srcset="assets/logos/spinor-light.webp">
    <img alt="spinor" src="assets/logos/spinor-light.png" width="480">
  </picture>
</p>

# spinor

**Go-style goroutines for Rust.** spinor runs many small tasks, called
**spins**, on a pool of worker threads. Each spin has its own stack. Spins
talk to each other over channels, the way goroutines do in Go.

spinor was built by reading Go's own runtime, in
[`src/runtime`](https://github.com/golang/go/tree/master/src/runtime),
and copying its ideas into Rust: the G, M and P model, local run queues,
work stealing, parking, and channels.

This repository holds two crates:

- **spinor** — the runtime library.
- **Spine** — a small C-like language that runs on spinor. It shows how a
  language can host spins. The language is the `spine-lang` crate, its
  standard library is `spine-lang-stdlib`, and the `spine` command is the
  `spine-lang-cli` crate.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" type="image/webp" srcset="assets/logos/spine-dark.webp">
    <source media="(prefers-color-scheme: dark)" srcset="assets/logos/spine-dark.png">
    <source type="image/webp" srcset="assets/logos/spine-light.webp">
    <img alt="Spine" src="assets/logos/spine-light.png" width="360">
  </picture>
</p>

## Why "syntax-agnostic"

spinor knows nothing about Spine, or about any other language. Its public
API is plain Rust: closures, channels of any value type, and a few
scheduling calls. Spine is one client of that API. An interpreter or a
compiler for another language can host spins in exactly the same way.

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

## Spine, the demo language

Spine looks like classic C: semicolons, braces, typed declarations, `if`,
`while` and `for`, and no pointers. Functions are written the Go way, with the
result type after the parameters, and every function must end in
`return`. `spin` starts a function as a spin.

```c
struct Point {
    int x;
    int y;
}

func walk(start Point, steps int, out chan Point) {
    Point p = start;
    int i = 0;
    while (i < steps) {
        p.x = p.x + 1;
        out <- p;                  // sends a copy
        i = i + 1;
    }
    close(out);
    return;
}

func main() {
    chan Point out = chan(0);
    spin walk(Point{x: 0, y: 7}, 3, out);
    Point p;
    while (recv(out, p)) {         // false once the channel is closed
        print(p);
    }
    return;
}
```

The rules in short:

- **Types:** `int`, `float`, `char`, `bool`, `string`, `chan T`, structs,
  tuples, lists, dicts and sets. Numbers convert as in C, and casts like `(int) x` do the
  rest. A function can return a tuple: `int q, int r = divmod(a, b);`.
- **Collections:** `list int`, `dict string int` and `set string`, with
  literals `[1, 2]`, `{"a": 1}` and `{"a", "b"}`, indexing `xs[i]` and
  `d[k]`, and `for (int x in xs)` loops, which also read a channel until it
  is closed. Dict keys and set elements come
  out in sorted order.
- **Closures:** `func (x int) int { return x * k; }` makes a function
  value of type `func(int) int`. It copies the outer variables it uses
  when it is made and can only read them, so closures share nothing and
  can go to spins and through channels. `map`, `filter`, `reduce` and
  `sort_by` take them.
- **nil and exceptions:** only an optional type such as `int?` or `Node?`
  can hold `nil`. `throw` takes any value and `catch` picks it by its
  type, in the style of early C++. Runtime errors arrive as the built-in
  `struct Error { string area; string msg; }`.
- **Values everywhere:** assigning, passing, `spin` arguments, channel
  sends and closures all make copies. Only channels are shared. So spins on different
  threads never share data they could both change.
- **Names:** keywords are lowercase. Only struct names start with a
  capital letter.
- **Concurrency:** `spin f(args);`, `yield;`, `c <- v;`, `<-c`,
  `recv(c, v)`, `for (T v in c)`, `close(c)`, `sleep(ms)`.
- **One file, one program.** No modules.
- A type checker finds mistakes before the program runs. If every spin is
  blocked, the program stops with a deadlock error, like Go.
- **Web applications:** an HTTP server with routes, templates, JSON,
  WebSockets and optional TLS, in the standard library. Each request
  arrives as a value on a channel; spins waiting on the network do not
  hold worker threads. See [`examples/web/`](examples/web/): a JSON API, a
  guestbook, a chat with rooms, and a job dashboard.
- **Custom hosts:** a Rust program can add its own functions (a database,
  say) and run Spine programs as `spine` does;
  [`examples/web/guestbook-sqlite/`](examples/web/guestbook-sqlite/) adds
  SQLite.

More examples are in [`examples/`](examples/).

## Build and run

The Rust version is pinned in `.tool-versions`. With
[asdf](https://asdf-vm.com):

```sh
asdf install
cargo test
cargo run --bin spine -- examples/pingpong.spn
cargo run --bin spine -- examples/structs.spn
cargo run --bin spine -- --workers 1 examples/interleave.spn   # one thread, fixed order
cargo run --bin spine -- examples/web/chat/chat.spn             # then open http://127.0.0.1:8080/
cargo run -p spine-sqlite-host -- examples/web/guestbook-sqlite/guestbook.spn
cargo run --release --bin spine -- examples/parallel.spn       # one worker per CPU
cargo run --release -p spinor --example parallel            # runtime benchmark
```

## How it works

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
- **Deadlocks.** When every worker is idle, nothing is queued and no timer
  is set, `run` reports a deadlock.

[`docs/DESIGN.md`](docs/DESIGN.md) maps each part to the Go function it
comes from.

## Measured results

On the test machine described below, release build:

| Test | 1 worker | 4 workers |
| --- | --- | --- |
| 8 CPU-bound spins (`spinor` example) | 65.6 ms | 17.0 ms (3.9x faster) |
| `parallel.spn`, 8 spins of Spine arithmetic | 0.470 s | 0.132 s (3.6x faster) |
| 20,000 tiny spins sending to one receiver | 144 ms | 201 ms (slower) |
| `many.spn`, 10,000 spins alive at once | 0.14 s, 48 MiB | 0.25 s, 48 MiB |

Spread-out work gets faster with more workers. Work that funnels into a
single spin does not: the threads mostly hand it back and forth.

### Test machine

These first numbers come from the cloud machine that Claude Duet worked
in, in late December 2026, when spinor was written:

- **CPU:** 4 virtual cores of an Intel Xeon at 2.30 GHz (AVX2, AVX-512),
  one thread per core, under a KVM hypervisor
- **Memory:** 15 GB
- **OS:** Ubuntu 24.04.5 LTS, Linux kernel 6.18
- **Rust:** 1.97.0, release build

It is a shared virtual machine, so timings vary from run to run; read the
numbers as a rough guide, not a precise benchmark.

## Optional pause hook (spinor 0.2.0)

spinor's Cargo feature `pause` (off by default) adds `pause_all()`. It holds
every other spin still and lists the spins, the channels and the run queues
as plain data, so a host can see a whole group of spins at one moment.
`Chan::from_parts` rebuilds a channel that already holds values. It does
not save a spin by itself, because a native stack cannot become data; it
is the part a host needs around its own saved spin state. Without the
feature nothing changes. See [the pause hook](docs/spinor/src/pause.md).

## Limits

- **x86-64 and ARM64, on Unix** (Linux and macOS). See
  [Platforms](#platforms) for the details and for what a new platform needs.
- **Fixed-size stacks.** Go grows stacks by copying them. Rust cannot do
  that, because it has no record of where pointers into a stack live. Each
  spin gets a fixed reservation (256 KiB by default, 8 MiB in Spine), and
  `stack_remaining()` lets a host stop deep recursion cleanly.
- **No forced preemption.** A spin that loops without calling spinor keeps
  its thread. Spine avoids this by calling `maybe_yield()` in every loop.
- **No `select`** across several channels yet.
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

## Docs and websites

The two docs books, written with [mdBook](https://rust-lang.github.io/mdBook/),
live next to the code in [`docs/spinor`](docs/spinor) and
[`docs/spine`](docs/spine). They include the agent skills and
[`docs/DESIGN.md`](docs/DESIGN.md), so each text is written once.

The Spine book has an API reference with a page for every function, in
the style of the PHP manual. The pages are generated from
`docs/spine/api/*.toml` by a test that also runs every example on them,
so the reference cannot drift from the code.

```sh
mdbook serve docs/spine        # http://localhost:3000
```

The websites are in their own repository,
[pi-foundry/pi-foundry.github.io](https://github.com/pi-foundry/pi-foundry.github.io),
which builds these books into
[pi-foundry.github.io/spinor](https://pi-foundry.github.io/spinor/) and
[pi-foundry.github.io/spine](https://pi-foundry.github.io/spine/).

## Editor support

[`syntax/`](syntax/) has Spine highlighting for Vim, VS Code, Sublime
Text, Emacs and nano, and for highlight.js, Prism, Pygments and Rouge,
all generated from one token list. See [`syntax/README.md`](syntax/README.md).

## Agent skills

The repository ships two [Agent Skills](https://agentskills.io) in
`.agents/skills/`, the project folder that Codex, Cursor and other agents
read:

- [`spine-language-primer`](.agents/skills/spine-language-primer/SKILL.md):
  how to write, run and debug Spine programs.
- [`spinor-integration-guide`](.agents/skills/spinor-integration-guide/SKILL.md):
  how spinor works inside, and how to embed it in your own language.

## Origin of the names

The names for Spinor and Spine are an obvious play on "spin" and a little
tribute to [Fishbone](https://fishbone.net/), a band I like a lot since my
dad brought a cassette copy of
"[Give a Monkey a Brain and He'll Swear He's the Center of the Universe](https://en.wikipedia.org/wiki/Give_a_Monkey_a_Brain_and_He%27ll_Swear_He%27s_the_Center_of_the_Universe)"
from an LA trip, and to [Eric Weinstein](https://www.eric-weinstein.com/)'s
[Geometric Unity](https://geometricunity.org/), a theory that I occasionally
attempt to grasp with the help of chatbots. The Spine logo also has some
influence from the [Ishikawa diagram](https://en.wikipedia.org/wiki/Ishikawa_diagram)
baked in, another thing my dad helped me get exposed to around the same
early-90s days. So, let's "Swim" into concurrency programming!

## License

MIT License - Copyright (c) 2026 Antonio Ognio

Made with ❤ from 🇵🇪. El Perú es clave 🔑.
