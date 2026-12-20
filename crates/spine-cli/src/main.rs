//! `spine [--workers N] FILE.spn`: run a Spine program.
//!
//! Exit codes: 0 success, 1 compile error, 2 runtime error, 3 deadlock,
//! 64 bad usage.

use std::io;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};

const USAGE: &str = "usage: spine [--workers N] FILE.spn";

fn main() -> ExitCode {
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
            _ if path.is_none() => path = Some(arg),
            _ => {
                eprintln!("{USAGE}");
                return ExitCode::from(64);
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
    let lib = spine_stdlib::library();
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
        Err(e) => {
            eprintln!("{path}: {e}");
            match e {
                spine::RunError::Deadlock { .. } => ExitCode::from(3),
                _ => ExitCode::from(2),
            }
        }
    }
}
