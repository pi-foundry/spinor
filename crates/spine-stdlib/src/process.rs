//! Running other programs, with tokio's process support: the spin waits
//! for the program without holding a worker thread.
//!
//! - `run(program, args, input, timeout_ms)` starts `program` with `args`
//!   (no shell, so nothing in the arguments is ever read as shell syntax),
//!   writes `input` to its standard input, and returns its exit code and
//!   everything it printed. A program still running after `timeout_ms` (0
//!   for no limit) is killed.
//! - `system(command)` is C's: it runs `command` through `/bin/sh -c`, with
//!   the program's own standard output and error, and returns the exit
//!   code. Never build its text from user input: use `run` for that.
//!
//! A program that cannot be started throws an `Error` with area
//! `"process"`; one that runs and fails gives its exit code.

use std::process::Stdio;
use std::time::Duration;

use spine::native::{Ctx, Library, NativeError};
use spine::value::Value;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

use crate::bridge;
use crate::http::{int, string, text};

type Result = std::result::Result<Value, NativeError>;

const PRELUDE: &str = r#"
// What a program run with `run` did. `code` is its exit code, or -1 when
// a signal ended it (a timeout, say).
struct ProcessResult {
    int code;
    string out;
    string err;
    bool timed_out;
}
"#;

fn fail(msg: impl Into<String>) -> NativeError {
    NativeError::new("process", msg)
}

fn strings(v: &Value) -> Vec<String> {
    match v {
        Value::List(items) => items.iter().map(|s| s.to_string()).collect(),
        other => unreachable!("expected a list string, got a {}", other.type_name()),
    }
}

fn run(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    let program = text(&args[0]).to_string();
    let argv = strings(&args[1]);
    let input = text(&args[2]).to_string();
    let timeout_ms = int(&args[3]);
    if timeout_ms < 0 {
        return Err(fail("run needs a timeout of 0 or more milliseconds"));
    }
    let shown = program.clone();
    let outcome = bridge::wait(async move {
        let mut child = Command::new(&program)
            .args(&argv)
            .stdin(if input.is_empty() {
                Stdio::null()
            } else {
                Stdio::piped()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| format!("cannot run {program}: {e}"))?;
        if let Some(mut stdin) = child.stdin.take() {
            // A program that exits without reading its input is fine.
            tokio::spawn(async move {
                let _ = stdin.write_all(input.as_bytes()).await;
            });
        }
        let waited = child.wait_with_output();
        if timeout_ms == 0 {
            return waited.await.map(|o| (o, false)).map_err(|e| e.to_string());
        }
        match tokio::time::timeout(Duration::from_millis(timeout_ms as u64), waited).await {
            Ok(o) => o.map(|o| (o, false)).map_err(|e| e.to_string()),
            // Dropping the child kills it (kill_on_drop).
            Err(_) => Ok((
                std::process::Output {
                    status: std::process::ExitStatus::default(),
                    stdout: Vec::new(),
                    stderr: Vec::new(),
                },
                true,
            )),
        }
    })
    .map_err(|e| fail(format!("run {shown}: {e}")))?;
    let (output, timed_out) = outcome;
    let code = if timed_out {
        -1
    } else {
        output.status.code().map_or(-1, i64::from)
    };
    Ok(ctx.new_struct(
        "ProcessResult",
        vec![
            Value::Int(code),
            string(String::from_utf8_lossy(&output.stdout).as_ref()),
            string(String::from_utf8_lossy(&output.stderr).as_ref()),
            Value::Bool(timed_out),
        ],
    ))
}

fn system(_: &mut Ctx, args: Vec<Value>) -> Result {
    let command = text(&args[0]).to_string();
    let shown = command.clone();
    let status = bridge::wait(async move {
        Command::new("/bin/sh")
            .arg("-c")
            .arg(&command)
            .status()
            .await
    })
    .map_err(|e| fail(format!("system({shown:?}): {e}")))?;
    Ok(Value::Int(status.code().map_or(-1, i64::from)))
}

pub fn add(lib: &mut Library) {
    lib.prelude(PRELUDE)
        .func(
            "run(program string, args list string, input string, timeout_ms int) ProcessResult",
            run,
        )
        .func("system(command string) int", system);
}
