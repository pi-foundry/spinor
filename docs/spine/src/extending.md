# Extending Spine from Rust

Spine programs never need Rust: the `spine` command has the whole standard
library. A program that needs something more, such as a database, can run
on a **custom host**: a small Rust program that adds functions to Spine's
library and then runs Spine programs exactly as `spine` does.

Rust crates cannot become callable from Spine by themselves. Each function
needs a binding: a few lines of Rust that turn Spine values into Rust
values, call the crate, and turn the result back. The example in
[`examples/web/guestbook-sqlite/`](https://github.com/pi-foundry/spinor/tree/wip/examples/web/guestbook-sqlite)
binds SQLite through the [rusqlite](https://crates.io/crates/rusqlite)
crate, and runs a guestbook that keeps its entries in a database:

```text
cargo run -p spine-sqlite-host -- examples/web/guestbook-sqlite/guestbook.spn
cargo run -p spine-sqlite-host -- examples/web/guestbook-sqlite/guestbook.spn --check
```

## A host in three parts

```rust
// main.rs
fn main() -> std::process::ExitCode {
    let mut lib = spine_stdlib::library();      // everything `spine` has
    sqlite::add(&mut lib);                      // plus the bindings
    spine_cli::run_cli(lib)                     // same command line, same exit codes
}
```

```rust
// sqlite.rs
pub fn add(lib: &mut Library) {
    lib.handle("Db")                            // a type programs hold but cannot look inside
        .func("db_open(path string) Db", db_open)
        .func("db_exec(db Db, sql string, params list string) int", db_exec)
        .func("db_query(db Db, sql string, params list string) list dict string string", db_query)
        .func("db_close(db Db)", db_close);
}
```

Each `func` takes a Spine signature and a Rust function
`fn(&mut Ctx, Vec<Value>) -> Result<Value, NativeError>`. The checker
checks every call against the signature before the program runs, so the
Rust side receives the types it declared.

## The rules a binding follows

- **Names.** Spine has no modules, so a binding's functions share one
  name space with everything else. Give them a prefix of their own
  (`db_`, `img_`, `redis_`). Adding a name the library already has stops
  the host with a message when it starts.
- **Values.** Arguments arrive as `spine::value::Value`: `Value::Int`,
  `Value::Str`, `Value::List` and so on, already checked against the
  signature. Return a `Value` the signature promises. `Ctx::new_struct`
  builds a struct from the library's prelude; `Ctx::zero` gives a type's
  zero value.
- **Handles.** `Library::handle("Db")` declares an opaque type. Wrap any
  `Send + Sync` Rust value with `Handle::new("Db", value)`; copies of the
  handle in Spine share the one value. Spine never looks inside.
- **Errors.** Return `NativeError::new("db", message)`: the program sees a
  thrown `Error{area: "db", msg: message}` it can catch. A panic in a
  binding is caught by the interpreter and becomes an `Error` with area
  `"native"`, so a bug does not end the program. Keep panics out of code
  that C calls back into: Spine catches them on the Rust side only.
- **Ownership and cleanup.** A handle's value is dropped when the last
  copy in the program is gone, so put cleanup in `Drop`. Offer an explicit
  close as well (`db_close`): a server may keep a value alive for a long
  time. After a close, calls should throw, not crash.
- **Threads.** Spins move between worker threads, so everything a binding
  keeps must be `Send + Sync`. Never hold a `std::sync::Mutex` guard
  across a call that can park the spin.
- **Blocking.** A call that can wait (a database, a socket, a slow disk)
  must not hold a worker thread. Either run it on a thread of its own and
  wait like this:

  ```rust
  let answer: spinor::Chan<T> = spinor::Chan::new(1);
  let reply = answer.clone();
  let guard = spinor::outside_work();          // the deadlock check waits for it
  send_to_my_thread(move || {
      let _ = reply.send(do_the_work());       // buffered: never waits
      drop(guard);                              // only after the send
  });
  let result = answer.recv();                  // parks this spin, not the thread
  ```

  or use `spinor::run_outside(|| ...)` for occasional calls (one thread per
  call). The SQLite binding keeps one thread per connection, because a
  `rusqlite::Connection` must not be used from two threads at once. For a
  crate built on tokio, `spine_stdlib::bridge::wait(future)` runs the
  future on the standard library's own I/O runtime and parks the spin
  until it is done.

## What this is not

- **No loading at run time.** Adding a crate means adding bindings to the
  host and rebuilding it with Cargo. Spine cannot download crates or load
  Rust libraries while it runs: Rust has no stable binary interface for
  that, and plugins in shared libraries are left for later.
- **No automatic bindings.** Every function is written by hand, on
  purpose: the binding decides what a Spine program may do with the
  crate.
