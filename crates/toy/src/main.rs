//! `toy FILE.toy`: run a program.
//!
//! Exit codes: 0 success, 1 compile error, 2 runtime error, 3 deadlock,
//! 64 bad usage.

use std::cell::RefCell;
use std::io;
use std::process::ExitCode;
use std::rc::Rc;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [path] = args.as_slice() else {
        eprintln!("usage: toy FILE.toy");
        return ExitCode::from(64);
    };
    let src = match std::fs::read_to_string(path) {
        Ok(src) => src,
        Err(e) => {
            eprintln!("toy: cannot read {path}: {e}");
            return ExitCode::from(64);
        }
    };
    let program = match toy::compile(&src) {
        Ok(program) => program,
        Err(errors) => {
            for e in errors {
                eprintln!("{path}:{e}");
            }
            return ExitCode::from(1);
        }
    };
    let out: toy::Output = Rc::new(RefCell::new(io::stdout()));
    match toy::interp::run(&program, out, &toy::Options::default()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{path}: {e}");
            match e {
                toy::RunError::Deadlock { .. } => ExitCode::from(3),
                _ => ExitCode::from(2),
            }
        }
    }
}
