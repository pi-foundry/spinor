# spinor

Go-style goroutines for Rust, called **spins**, plus a tiny C-like toy
language to drive them. Built by studying Go's own runtime
(`src/runtime/proc.go`, `asm_amd64.s`, `stack.go`, `chan.go`).

```c
fn producer(c) {
    c <- 42;
    close(c);
}

fn main() {
    let c = chan(0);          // unbuffered
    spin producer(c);         // like Go's `go producer(c)`
    print(<-c);               // 42
}
```

## Layout

| Path | What it is |
| --- | --- |
| `crates/spinor` | The runtime library: spins, scheduler, sleep, channels |
| `crates/toy` | The toy language (working name): lexer, parser, checker, interpreter, `toy` command |
| `examples/` | Demo programs in the toy language |
| `docs/DESIGN.md` | Short design notes and the main decisions |

## Try it

```sh
cargo test
cargo run -p toy -- examples/interleave.toy
cargo run -p toy -- examples/pingpong.toy
cargo run -p toy -- examples/pipeline.toy
cargo run -p toy -- examples/busy.toy      # time-slice preemption at safe points
cargo run --release -p toy -- examples/many.toy
cargo run -p toy -- examples/deadlock.toy  # exits with code 3
```

The Rust toolchain version is pinned in `.tool-versions` (asdf).

## spinor in Rust

```rust
use std::time::Duration;

spinor::run(|| {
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
`maybe_yield`, `stack_remaining`, `current`, `live_spins`, and
`Chan<T>` with `send`, `recv`, `close`.

## What this version does, and does not do

- One OS thread, one scheduler (one M with one P, in Go's terms).
- Real stackful spins: a hand-written x86-64 switch saves six registers and
  swaps the stack pointer. Other CPUs are not supported yet (ARM64 is next).
- Fixed-size stacks (`mmap` + a guard page), lazily backed by the OS. They
  never grow or move: Rust has no stack maps, so Go's copying is impossible.
- Cooperative scheduling: spins stop at `yield_now`, `sleep`, channel
  operations, and `maybe_yield` when their 10 ms slice is used up.
- Channels without `select`, buffered and unbuffered, with `close`.
- `run` returns when every spin has finished (Go exits when `main` returns),
  and reports a deadlock when all spins are blocked.

Known limits:

- Each stack is two memory mappings. Linux allows 65,530 mappings per
  process by default (`vm.max_map_count`), so about 32,000 spins can be
  alive at once.
- After a deadlock or a panic, values living on the stacks of blocked spins
  are leaked, not dropped.
- The MXCSR and x87 control registers are not saved across switches.
