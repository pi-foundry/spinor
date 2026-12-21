# A minimal host, complete

A whole Rust program that hosts a tiny "language" (ints and channels) on
spinor and uses every step of the embedding recipe: values that are
`Send`, `go` as `spinor::spin`, channels, a safe point in a loop, a
stack check on each call, errors carried out of spins, shared output, and
a deterministic run with one worker next to a run with four.

It was compiled and run against spinor 0.1.0 with clippy clean. It prints
`total 2999999` twice.

```toml
[dependencies]
spinor = { git = "https://github.com/pi-foundry/spinor", branch = "wip" }
```

```rust
//! A minimal host: a "language" whose values are ints and channels,
//! showing every step of the embedding recipe.

use std::io::Write;
use std::panic::{self, AssertUnwindSafe};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The host language's values. Must be Send + 'static.
#[derive(Clone, Debug)]
enum Value {
    Int(i64),
    Chan(spinor::Chan<Value>),
}

/// A language-level error, carried out of a spin as a panic payload.
#[derive(Debug)]
struct LangError(String);

/// Shared, immutable program state; every spin holds a clone.
#[derive(Clone)]
struct Host {
    out: Arc<Mutex<dyn Write + Send>>,
    stack_reserve: usize,
}

impl Host {
    fn print(&self, line: &str) {
        // Lock, write, unlock: no switch while the guard is held.
        let mut out = self.out.lock().unwrap();
        writeln!(out, "{line}").unwrap();
    }

    /// A "function call" in the host language, with the stack check.
    fn call(&self, depth: u64) -> Result<u64, LangError> {
        if spinor::stack_remaining().is_some_and(|left| left < self.stack_reserve) {
            return Err(LangError(format!("stack overflow at depth {depth}")));
        }
        if depth == 0 { Ok(0) } else { Ok(1 + self.call(depth - 1)?) }
    }

    /// `go worker(id, results)` in the host language.
    fn go_worker(&self, id: i64, results: Value) {
        let me = self.clone();                      // arguments evaluated by the parent
        spinor::spin(move || {
            if let Err(e) = me.worker(id, results) {
                panic::resume_unwind(Box::new(e));  // ends the run with a LangError
            }
        });
    }

    fn worker(&self, id: i64, results: Value) -> Result<(), LangError> {
        let Value::Chan(results) = results else {
            return Err(LangError("not a channel".into()));
        };
        let mut sum = 0;
        for i in 0..1_000_000 {
            sum += i % (id + 1);
            spinor::maybe_yield();                  // a safe point at the loop back-edge
        }
        spinor::sleep(Duration::from_millis(1));
        results
            .send(Value::Int(sum))
            .map_err(|_| LangError("send on closed channel".into()))
    }

    fn main(&self) -> Result<(), LangError> {
        self.call(1_000)?;
        let results = spinor::Chan::new(0);
        for id in 0..4 {
            self.go_worker(id, Value::Chan(results.clone()));
        }
        let mut total = 0;
        for _ in 0..4 {
            match results.recv() {
                Some(Value::Int(n)) => total += n,
                Some(other) => return Err(LangError(format!("expected an int, got {other:?}"))),
                None => return Err(LangError("channel closed".into())),
            }
        }
        self.print(&format!("total {total}"));
        Ok(())
    }
}

fn run_program(workers: usize) -> Result<(), String> {
    let host = Host {
        out: Arc::new(Mutex::new(std::io::stdout())),
        stack_reserve: 128 * 1024,
    };
    let config = spinor::Config::default()
        .stack_size(8 << 20)
        .workers(workers);
    let result = panic::catch_unwind(AssertUnwindSafe(|| {
        spinor::run_with(config, move || {
            if let Err(e) = host.main() {
                panic::resume_unwind(Box::new(e));
            }
        })
    }));
    match result {
        Ok(Ok(())) => Ok(()),
        Ok(Err(spinor::RunError::Deadlock { blocked })) => {
            Err(format!("deadlock: {blocked} spins blocked"))
        }
        Ok(Err(other)) => Err(other.to_string()),
        Err(payload) => match payload.downcast::<LangError>() {
            Ok(e) => Err(format!("runtime error: {}", e.0)),
            Err(p) => panic::resume_unwind(p),      // a real bug: keep unwinding
        },
    }
}

fn main() {
    for workers in [1, 4] {
        if let Err(e) = run_program(workers) {
            eprintln!("{e}");
            std::process::exit(2);
        }
    }
}
```
