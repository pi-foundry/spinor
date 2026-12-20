//! Structured logging: one JSON object per line.
//!
//! ```text
//! {"time":"2026-12-20T23:14:41.512Z","level":"info","msg":"started","port":"8080"}
//! ```
//!
//! Lines go to standard error until `log_file(path, max_bytes, keep)` sends
//! them to a file instead: appended, and rotated by the file-rotate crate
//! once the file passes `max_bytes` (`app.log` becomes `app.log.1`, the old
//! `.1` becomes `.2`, and so on, keeping `keep` old files). `log_level`
//! drops lines below a level. Lines from different spins never mix: each
//! is written whole, and flushed at once, so a crash loses nothing that
//! was logged.

use std::io::Write;
use std::path::Path;
use std::sync::{Mutex, MutexGuard, OnceLock};

use file_rotate::compression::Compression;
use file_rotate::suffix::AppendCount;
use file_rotate::{ContentLimit, FileRotate};
use serde_json::{Map, Value as Json};
use spine::native::{Ctx, Library, NativeError};
use spine::value::Value;

use crate::http::{dict_pairs, int, text};

type Result = std::result::Result<Value, NativeError>;

fn fail(msg: impl Into<String>) -> NativeError {
    NativeError::new("log", msg)
}

const LEVELS: [&str; 4] = ["debug", "info", "warn", "error"];

/// Where log lines go, shared by the whole process.
struct Logger {
    min: usize,
    file: Option<(String, FileRotate<AppendCount>)>,
}

fn logger() -> MutexGuard<'static, Logger> {
    static LOGGER: OnceLock<Mutex<Logger>> = OnceLock::new();
    LOGGER
        .get_or_init(|| Mutex::new(Logger { min: 1, file: None }))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

fn log(level: usize, args: &[Value]) -> Result {
    let mut logger = logger();
    if level < logger.min {
        return Ok(Value::Bool(false));
    }
    let now = jiff::Timestamp::from_millisecond(crate::time::now_ms())
        .map(|t| t.to_string())
        .unwrap_or_default();
    let mut line = Map::new();
    line.insert("time".into(), Json::String(now));
    line.insert("level".into(), Json::String(LEVELS[level].into()));
    line.insert("msg".into(), Json::String(text(&args[0]).to_string()));
    for (k, v) in dict_pairs(&args[1]) {
        // The three names above keep their meaning.
        if !line.contains_key(&k) {
            line.insert(k, Json::String(v));
        }
    }
    let mut out = Json::Object(line).to_string();
    out.push('\n');
    match &mut logger.file {
        Some((path, file)) => file
            .write_all(out.as_bytes())
            .and_then(|_| file.flush())
            .map_err(|e| fail(format!("cannot write the log {path}: {e}")))?,
        None => {
            let _ = std::io::stderr().lock().write_all(out.as_bytes());
        }
    }
    Ok(Value::Bool(false))
}

fn log_debug(_: &mut Ctx, args: Vec<Value>) -> Result {
    log(0, &args)
}

fn log_info(_: &mut Ctx, args: Vec<Value>) -> Result {
    log(1, &args)
}

fn log_warn(_: &mut Ctx, args: Vec<Value>) -> Result {
    log(2, &args)
}

fn log_error(_: &mut Ctx, args: Vec<Value>) -> Result {
    log(3, &args)
}

fn log_level(_: &mut Ctx, args: Vec<Value>) -> Result {
    let name = text(&args[0]);
    let Some(min) = LEVELS.iter().position(|l| *l == name) else {
        return Err(fail(format!(
            "unknown level {name:?}; use debug, info, warn or error"
        )));
    };
    logger().min = min;
    Ok(Value::Bool(false))
}

/// `log_file(path, max_bytes, keep)`; `log_file("", 0, 0)` goes back to
/// standard error. `max_bytes` 0 means never rotate.
fn log_file(_: &mut Ctx, args: Vec<Value>) -> Result {
    let path = text(&args[0]);
    let (max_bytes, keep) = (int(&args[1]), int(&args[2]));
    if path.is_empty() {
        logger().file = None;
        return Ok(Value::Bool(false));
    }
    if max_bytes < 0 || keep < 0 {
        return Err(fail("log_file needs a size and a count of 0 or more"));
    }
    let full = std::path::absolute(Path::new(path))
        .map_err(|e| fail(format!("cannot use the log file {path}: {e}")))?;
    // Fail here, with a clear message, if the file cannot be written.
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&full)
        .map_err(|e| fail(format!("cannot open the log file {path}: {e}")))?;
    let limit = if max_bytes == 0 {
        ContentLimit::None
    } else {
        ContentLimit::BytesSurpassed(max_bytes as usize)
    };
    let file = FileRotate::new(
        &full,
        AppendCount::new(keep.max(1) as usize),
        limit,
        Compression::None,
        None,
    );
    logger().file = Some((path.to_string(), file));
    Ok(Value::Bool(false))
}

pub fn add(lib: &mut Library) {
    lib.func(
        "log_debug(msg string, fields dict string string)",
        log_debug,
    )
    .func("log_info(msg string, fields dict string string)", log_info)
    .func("log_warn(msg string, fields dict string string)", log_warn)
    .func(
        "log_error(msg string, fields dict string string)",
        log_error,
    )
    .func("log_level(level string)", log_level)
    .func("log_file(path string, max_bytes int, keep int)", log_file);
}
