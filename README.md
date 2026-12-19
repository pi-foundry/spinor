# spinor and Spine

**spinor** is a Rust library for Go-style goroutines, called **spins**,
running on a pool of worker threads. It was built by studying Go's own
runtime (`src/runtime/proc.go`, `asm_amd64.s`, `stack.go`, `chan.go`).

**Spine** is a small C-like language that runs on spinor. It is one client
of spinor: spinor knows nothing about Spine, so any interpreter or compiler
written in Rust can host spins the same way.

```c
struct Point {
    int x;
    int y;
}

func producer(c chan Point) {
    c <- Point{x: 1, y: 2};
    close(c);
    return;
}

func main() {
    chan Point c = chan(0);     // unbuffered
    spin producer(c);           // like Go's `go producer(c)`
    Point p;
    while (recv(c, p)) {        // false once c is closed and empty
        print(p);
    }
    return;
}
```

## Layout

| Path | What it is |
| --- | --- |
| `crates/spinor` | The runtime library: spins, worker threads, sleep, channels |
| `crates/spine` | The Spine language: lexer, parser, type checker, interpreter, `spine` command |
| `examples/` | Spine programs (`.spn`) |
| `docs/DESIGN.md` | Design notes and the main decisions |

## Try it

```sh
cargo test
cargo run -p spine -- examples/pingpong.spn
cargo run -p spine -- examples/pipeline.spn
cargo run -p spine -- examples/structs.spn
cargo run -p spine -- --workers 1 examples/interleave.spn   # fixed order
cargo run --release -p spine -- --workers 1 examples/parallel.spn
cargo run --release -p spine -- examples/parallel.spn       # one worker per CPU
cargo run -p spine -- examples/deadlock.spn                  # exits with code 3
cargo run --release -p spinor --example parallel             # spinor benchmark
```

The Rust toolchain version is pinned in `.tool-versions` (asdf).

## Spine in one page

- **Types:** `int` (64-bit), `bool`, `string`, `chan T`, and structs.
  No pointers. Everything is a value and can be changed; assigning,
  passing, `spin` arguments and channel sends make copies. Only channels
  are shared.
- **Declarations, C style:** `int i = 0;`, `Point p;` (zero value),
  `chan int c = chan(4);`. Channels have no zero value.
- **Functions, Go style:** `func add(a int, b int) int { return a + b; }`.
  Every path must end in `return` (`return;` when there is no result type).
- **Structs:** `struct Point { int x; int y; }`, `Point{x: 1}`, `p.x = 2;`.
- **Names:** keywords are lowercase. Only struct names start with a
  capital letter; functions, variables and fields start lowercase.
- **Control:** `if` / `else`, `while`, blocks. No modules: one file per program.
- **Concurrency:** `spin f(args);`, `yield;`, `c <- v;`, `<-c` (the zero
  value once closed), `recv(c, v)`, `close(c)`, `sleep(ms)`.
- **Built-ins:** `print(...)`, `len(string or chan)`, plus the above.
- The program ends when `main` and every spin have finished, or reports
  a deadlock when all spins are blocked.

## spinor in Rust

```rust
use std::time::Duration;

let config = spinor::Config::default(); // .workers(n), .stack_size(bytes), ...
spinor::run_with(config, || {
    let ch = spinor::Chan::new(0);
    let tx = ch.clone();
    spinor::spin(move || {
        spinor::sleep(Duration::from_millis(5));
        tx.send("hello").unwrap();
    });
    assert_eq!(ch.recv(), Some("hello"));
})?;
```

API: `run`, `run_with(Config)`, `spin`, `yield_now`, `sleep`,
`maybe_yield`, `stack_remaining`, `current`, `live_spins`, `workers`, and
`Chan<T>` with `send`, `recv`, `close`. Spins need `Send` closures because
they move between threads.

## What this version does, and does not do

- M:N scheduling like Go: one worker thread per CPU by default, each with
  its own run queue and `runnext` slot, a global queue, and work stealing.
  `Config::workers(1)` gives a fixed, repeatable order.
- Real stackful spins: a hand-written x86-64 switch saves six registers and
  swaps the stack pointer. Other CPUs are not supported yet (ARM64 is next).
- Fixed-size stacks (`mmap` + a guard page), lazily backed by the OS. They
  never grow or move: Rust has no stack maps, so Go's copying is impossible.
- Cooperative scheduling: spins stop at `yield_now`, `sleep`, channel
  operations, and `maybe_yield` once their 10 ms slice is used up.
- Channels without `select`, buffered and unbuffered, with `close`.

Known limits:

- Each stack is two memory mappings. Linux allows 65,530 mappings per
  process by default (`vm.max_map_count`), so about 32,000 spins can be
  alive at once.
- After a deadlock or a panic, values living on the stacks of blocked spins
  are leaked, not dropped.
- Inside a spin, do not hold a `std::sync::Mutex` guard or a thread-local
  reference across `yield_now`, `sleep`, a channel operation or
  `maybe_yield`: the spin may continue on another thread.
- A spin in a tight loop that never calls spinor keeps its worker busy.
- The MXCSR and x87 control registers are not saved across switches.
