//! The `spine` command as a library, so a custom host can run Spine
//! programs the same way with more native functions:
//!
//! ```no_run
//! fn main() -> std::process::ExitCode {
//!     let mut lib = spine_stdlib::library();
//!     // lib.func("db_open(path string) Db", db_open) and the like.
//!     spine_cli::run_cli(lib)
//! }
//! ```
//!
//! `spine [--workers N] FILE.spn [ARGS...]`: the words after the file go
//! to the program, for `argc` and `argv`.
//!
//! Exit codes: 0 success, 1 compile error, 2 runtime error, 3 deadlock,
//! 64 bad usage, or the code the program gave `exit`.

use std::io;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};

use spine::native::Library;

const USAGE: &str = "usage: spine [--workers N] FILE.spn [ARGS...]";

/// Read the command line, compile the file with `lib`, run it, and give
/// the exit code to return from `main`.
pub fn run_cli(lib: Library) -> ExitCode {
    let mut options = spine::Options::default();
    let mut path = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-w" | "--workers" => match args.next().and_then(|n| n.parse().ok()).filter(|n| *n > 0)
            {
                Some(n) => options.workers = n,
                None => {
                    eprintln!("{USAGE}\n--workers needs a number above 0");
                    return ExitCode::from(64);
                }
            },
            "-h" | "--help" => {
                println!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            _ => {
                // The file, then the program's own arguments, untouched.
                path = Some(arg);
                break;
            }
        }
    }
    let Some(path) = path else {
        eprintln!("{USAGE}");
        return ExitCode::from(64);
    };
    let src = match std::fs::read_to_string(&path) {
        Ok(src) => src,
        Err(e) => {
            eprintln!("spine: cannot read {path}: {e}");
            return ExitCode::from(64);
        }
    };
    options.args = std::iter::once(path.clone()).chain(args).collect();
    let program = match spine::compile_with(&src, &lib) {
        Ok(program) => program,
        Err(errors) => {
            for e in errors {
                eprintln!("{path}:{e}");
            }
            return ExitCode::from(1);
        }
    };
    let out: spine::Output = Arc::new(Mutex::new(io::stdout()));
    match spine::interp::run_with(&program, &lib, out, &options) {
        Ok(()) => ExitCode::SUCCESS,
        // C keeps the low 8 bits of an exit code, and so does the shell.
        Err(spine::RunError::Exit { code }) => ExitCode::from(code as u8),
        Err(e) => {
            eprintln!("{path}: {e}");
            match e {
                spine::RunError::Deadlock { .. } => ExitCode::from(3),
                _ => ExitCode::from(2),
            }
        }
    }
}
