# Getting started

spinor needs Rust 1.88 or newer and an x86-64 or ARM64 CPU on a Unix
system: Linux or macOS, Apple silicon included (see
[Platforms](limits.md#platforms)). Its
only dependency is `libc`.

```toml
[dependencies]
spinor = "0.1"
```

Until the first release reaches crates.io, use the Git repository:

```toml
[dependencies]
spinor = { git = "https://github.com/pi-foundry/spinor", branch = "wip" }
```

## A first spin

`run` starts its closure as the first spin and returns when every spin has
finished. Inside, `spin` starts more spins, like Go's `go` statement.

```rust
use std::time::Duration;

fn main() {
    spinor::run(|| {
        let ch = spinor::Chan::new(0);          // unbuffered channel
        let tx = ch.clone();
        spinor::spin(move || {                   // like Go's `go`
            spinor::sleep(Duration::from_millis(5));
            tx.send("hello").unwrap();
        });
        assert_eq!(ch.recv(), Some("hello"));
    })
    .expect("no deadlock");
}
```

`sleep` and a channel that has to wait park only the spin. Its worker
thread goes on running other spins.

## More workers, or one

By default spinor starts one worker thread per CPU, like Go's
`GOMAXPROCS`. With one worker, the order of execution is fixed, which
makes tests repeatable:

```rust
let config = spinor::Config::default().workers(1);
spinor::run_with(config, || { /* ... */ }).unwrap();
```

## A deadlock is an error

When every spin waits and nothing can wake one, `run` returns
`RunError::Deadlock`, the way Go prints
`all spins are asleep - deadlock!`:

```rust
let result = spinor::run(|| {
    let ch: spinor::Chan<i32> = spinor::Chan::new(0);
    ch.recv();                                   // nobody ever sends
});
assert!(matches!(result, Err(spinor::RunError::Deadlock { .. })));
```
