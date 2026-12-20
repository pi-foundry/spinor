//! A custom Spine host: the `spine` command, plus SQLite functions written
//! in Rust with the rusqlite crate. Build and run it with Cargo:
//!
//! ```text
//! cargo run -p spine-sqlite-host -- examples/web/guestbook-sqlite/guestbook.spn
//! ```
//!
//! Spine itself is unchanged: the interpreter only learns new functions
//! and a new handle type through its `Library`, as the standard library
//! does. Adding another crate means adding bindings here and rebuilding
//! this program; Spine cannot load Rust crates at run time.

fn main() -> std::process::ExitCode {
    spine_cli::run_cli(spine_sqlite_host::library())
}
