//! Structured logging and wall-clock milliseconds, for servers.
//!
//! `log_info(msg, fields)` (and `log_warn`, `log_error`) writes one JSON
//! object per line to standard error:
//!
//! ```text
//! {"time":"2026-12-20T22:41:07.512Z","level":"info","msg":"started","port":"8080"}
//! ```
//!
//! so a log collector can read it, and a person can grep it. Lines from
//! different spins never mix: each is written whole.

use std::io::Write;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Map, Value as Json};
use spine::native::{Ctx, Library, NativeError};
use spine::value::Value;

use crate::http::{dict_pairs, int, text};

type Result = std::result::Result<Value, NativeError>;

fn now_ms() -> i64 {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_millis() as i64,
        Err(e) => -(e.duration().as_millis() as i64),
    }
}

/// `ms` after 1970 as RFC 3339 in UTC, with milliseconds.
fn iso(ms: i64) -> String {
    let secs = ms.div_euclid(1000);
    let millis = ms.rem_euclid(1000);
    let days = secs.div_euclid(86_400);
    let rest = secs.rem_euclid(86_400);
    // Howard Hinnant's days-to-civil algorithm, for the proleptic Gregorian
    // calendar.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{millis:03}Z",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

fn time_ms(_: &mut Ctx, _: Vec<Value>) -> Result {
    Ok(Value::Int(now_ms()))
}

fn iso_time(_: &mut Ctx, args: Vec<Value>) -> Result {
    Ok(Value::Str(iso(int(&args[0])).into()))
}

fn log(level: &str, args: &[Value]) -> Result {
    let mut line = Map::new();
    line.insert("time".into(), Json::String(iso(now_ms())));
    line.insert("level".into(), Json::String(level.into()));
    line.insert("msg".into(), Json::String(text(&args[0]).to_string()));
    for (k, v) in dict_pairs(&args[1]) {
        // The three names above stay as they are.
        if !line.contains_key(&k) {
            line.insert(k, Json::String(v));
        }
    }
    let mut text = Json::Object(line).to_string();
    text.push('\n');
    let _ = std::io::stderr().lock().write_all(text.as_bytes());
    Ok(Value::Bool(false))
}

fn log_info(_: &mut Ctx, args: Vec<Value>) -> Result {
    log("info", &args)
}

fn log_warn(_: &mut Ctx, args: Vec<Value>) -> Result {
    log("warn", &args)
}

fn log_error(_: &mut Ctx, args: Vec<Value>) -> Result {
    log("error", &args)
}

pub fn add(lib: &mut Library) {
    lib.func("time_ms() int", time_ms)
        .func("iso_time(ms int) string", iso_time)
        .func("log_info(msg string, fields dict string string)", log_info)
        .func("log_warn(msg string, fields dict string string)", log_warn)
        .func(
            "log_error(msg string, fields dict string string)",
            log_error,
        );
}

#[cfg(test)]
mod tests {
    use super::iso;

    #[test]
    fn iso_dates() {
        assert_eq!(iso(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(iso(951_782_400_000), "2000-02-29T00:00:00.000Z");
        assert_eq!(iso(1_798_000_000_123), "2026-12-23T04:26:40.123Z");
        assert_eq!(iso(-1), "1969-12-31T23:59:59.999Z");
    }
}
