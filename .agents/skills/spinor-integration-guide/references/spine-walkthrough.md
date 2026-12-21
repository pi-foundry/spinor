# How Spine hosts spinor

Spine (`crates/spine`) is a tree-walking interpreter. Every place it
touches spinor is in `src/interp.rs` and `src/value.rs`. Use it as the
reference host.

| Spine construct | Code | spinor call |
| --- | --- | --- |
| program start | `interp::run` | `spinor::run_with(Config::default().stack_size(8 MiB).workers(n), ...)`, wrapped in `catch_unwind` |
| `spin f(a, b);` | `Interp::stmt`, `Stmt::Spin` | arguments evaluated by the parent, then `spinor::spin(move \|\| me.spin_body(name, args, pos))` |
| `spin print(...);` (a built-in) | same arm | the copied arguments are bound to temporary names in a fresh scope, then spun |
| `yield;` | `Stmt::Yield` | `spinor::yield_now()` |
| `sleep(ms)` | `Interp::builtin` | `spinor::sleep(Duration::from_millis(ms))` |
| `chan(n)` | `Interp::builtin` | `spinor::Chan::new(n)` inside `Value::Chan` |
| `c <- v;` | `Stmt::Send` | `Chan::send`; `Err(SendError)` becomes "send on closed channel" |
| `<-c` | `Expr::Recv` | `Chan::recv`; `None` becomes the zero value of the element type (the checker records that type in the AST) |
| `recv(c, v)` | `Interp::builtin` | `Chan::recv`; stores into `v` and returns `true`, or returns `false` on `None` |
| `close(c)` | `Interp::builtin` | `Chan::close`; `CloseError` becomes "close of closed channel" |
| every `while` iteration | `Stmt::While` | `spinor::maybe_yield()` |
| every function call | `Interp::call` | `spinor::maybe_yield()`, then a `stack_remaining()` check against a 128 KiB reserve: "stack overflow in a call to `f`" |
| runtime error in any spin | `Interp::spin_body` | `panic::resume_unwind(Box::new(RuntimeError))`, downcast after `run_with` |
| deadlock | `interp::run` | `spinor::RunError::Deadlock { blocked }` mapped to Spine's `RunError::Deadlock` (exit code 3) |
| `print` | `Interp::builtin` | none: one `Arc<Mutex<dyn Write + Send>>` shared by all spins, locked for one line |

## Design choices worth copying

- **Values are copied; only channels are shared.** `Value` is
  `Int | Bool | Str(Arc<str>) | Chan(spinor::Chan<Value>) |
  Struct(Arc<StructInfo>, Vec<Value>)`. Strings are immutable behind an
  `Arc`, so copying is cheap and nothing mutable is shared between
  threads. This is why Spine needs no locks of its own.
- **The interpreter is an `Arc`.** `Interp(Arc<Inner>)` holds the
  functions, struct layouts, output and settings. Each spin clones it.
- **Large stacks, checked.** 8 MiB per spin costs nothing until used (the
  OS backs touched pages only); the 128 KiB reserve leaves room for the
  interpreter's own frames and for printing the error.
- **All checking happens before running.** The type checker
  (`src/check.rs`) rejects programs that would fail in ways spinor cannot
  report well, for example a channel with no element type.
- **Tests run on 1 and 4 workers.** `tests/programs.rs` runs each program
  with `workers: 1` for exact output, and with 4 workers checking content
  that does not depend on order.
