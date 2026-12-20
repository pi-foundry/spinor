//! Time beyond C's `<time.h>`: milliseconds since the Unix epoch, RFC 3339,
//! IANA time zones, and calendar arithmetic, with the jiff crate.
//!
//! Units: the C functions (`time`, `localtime`, `gmtime`, `mktime`,
//! `difftime`) count **seconds**, as in C. The `time_` functions and
//! `rfc3339` count **milliseconds**, which is what web code and JSON
//! usually carry. `time_ms() / 1000` is `time()`.
//!
//! A zone is an IANA name such as `"America/Lima"` or `"Europe/Madrid"`,
//! `"UTC"`, or `"local"` for the machine's own zone. Names come from the
//! system's time zone database (`/usr/share/zoneinfo`).

use jiff::civil::DateTime;
use jiff::tz::{Offset, TimeZone};
use jiff::{SignedDuration, Span, Timestamp, ToSpan, Unit, ZonedDateTime as Zoned};
use spine::native::{Ctx, Library, NativeError};
use spine::value::Value;

use crate::http::{int, string, text};

type Result = std::result::Result<Value, NativeError>;

fn fail(msg: impl Into<String>) -> NativeError {
    NativeError::new("time", msg)
}

fn zone(name: &str) -> std::result::Result<TimeZone, NativeError> {
    match name {
        "local" | "" => Ok(TimeZone::system()),
        "UTC" | "utc" | "Z" => Ok(TimeZone::UTC),
        _ => TimeZone::get(name).map_err(|_| {
            fail(format!(
                "unknown time zone {name:?}; use an IANA name such as \"America/Lima\", \"UTC\" or \"local\""
            ))
        }),
    }
}

fn stamp(ms: i64) -> std::result::Result<Timestamp, NativeError> {
    Timestamp::from_millisecond(ms)
        .map_err(|_| fail(format!("{ms} ms is outside the years -9999 to 9999")))
}

fn zoned(ms: i64, tz: &str) -> std::result::Result<Zoned, NativeError> {
    Ok(stamp(ms)?.to_zoned_datetime(zone(tz)?))
}

pub(crate) fn now_ms() -> i64 {
    Timestamp::now().as_millisecond()
}

fn time_ms(_: &mut Ctx, _: Vec<Value>) -> Result {
    Ok(Value::Int(now_ms()))
}

/// `rfc3339(ms, tz)`: `2026-12-20T18:13:11.250-05:00`, or with `Z` in UTC.
/// Milliseconds appear only when there are some.
fn rfc3339(_: &mut Ctx, args: Vec<Value>) -> Result {
    let ts = stamp(int(&args[0]))?;
    let tz = text(&args[1]);
    let text = if matches!(tz, "UTC" | "utc" | "Z") {
        ts.to_string()
    } else {
        let offset = zone(tz)?.to_offset(ts);
        ts.display_with_offset(offset).to_string()
    };
    Ok(string(text))
}

fn rfc3339_parse(_: &mut Ctx, args: Vec<Value>) -> Result {
    let s = text(&args[0]);
    let ts: Timestamp = s.trim().parse().map_err(|e| {
        fail(format!(
            "{s:?} is not an RFC 3339 time (like 2026-12-20T18:13:11-05:00): {e}"
        ))
    })?;
    Ok(Value::Int(ts.as_millisecond()))
}

/// `time_format(ms, format, tz)`: strftime in a zone. Besides C's `%Y`,
/// `%m`, `%d`, `%H`, `%M`, `%S`, `%A`, `%B` and the rest, `%f` gives the
/// fraction of a second, `%z` the offset (`-0500`), `%:z` (`-05:00`) and
/// `%Q` the zone's name.
fn time_format(_: &mut Ctx, args: Vec<Value>) -> Result {
    let z = zoned(int(&args[0]), text(&args[2]))?;
    let format = text(&args[1]);
    let mut out = String::new();
    jiff::fmt::strtime::format(format, &z)
        .map(|s| out = s)
        .map_err(|e| fail(format!("time_format: {e}")))?;
    Ok(string(out))
}

/// `time_parse(s, format, tz)`: the reverse of `time_format`. A text with
/// no offset or zone of its own is read in `tz`.
fn time_parse(_: &mut Ctx, args: Vec<Value>) -> Result {
    let (s, format, tz) = (text(&args[0]), text(&args[1]), text(&args[2]));
    let parsed = jiff::fmt::strtime::parse(format, s)
        .map_err(|e| fail(format!("{s:?} does not match {format:?}: {e}")))?;
    let ts = match parsed.to_timestamp() {
        Ok(ts) => ts,
        Err(_) => {
            let dt: DateTime = parsed
                .to_datetime()
                .map_err(|e| fail(format!("{s:?} does not give a whole date and time: {e}")))?;
            dt.to_zoned_datetime(zone(tz)?)
                .map_err(|e| fail(format!("{s:?} in {tz}: {e}")))?
                .timestamp()
        }
    };
    Ok(Value::Int(ts.as_millisecond()))
}

/// Seconds east of UTC in `tz` at `ms`: `-18000` in Lima.
fn time_offset(_: &mut Ctx, args: Vec<Value>) -> Result {
    let ts = stamp(int(&args[0]))?;
    let offset: Offset = zone(text(&args[1]))?.to_offset(ts);
    Ok(Value::Int(offset.seconds() as i64))
}

fn unit(name: &str) -> std::result::Result<Unit, NativeError> {
    Ok(match name {
        "ms" | "millisecond" | "milliseconds" => Unit::Millisecond,
        "s" | "second" | "seconds" => Unit::Second,
        "min" | "minute" | "minutes" => Unit::Minute,
        "h" | "hour" | "hours" => Unit::Hour,
        "day" | "days" => Unit::Day,
        "week" | "weeks" => Unit::Week,
        "month" | "months" => Unit::Month,
        "year" | "years" => Unit::Year,
        _ => {
            return Err(fail(format!(
                "unknown unit {name:?}; use ms, s, min, h, day, week, month or year"
            )));
        }
    })
}

/// `time_add(ms, n, unit, tz)`: `n` units later (or earlier, if negative).
/// Days, weeks, months and years follow the calendar in `tz`, so adding a
/// day across a clock change keeps the time of day, and adding a month to
/// January 31 gives the last day of February.
fn time_add(_: &mut Ctx, args: Vec<Value>) -> Result {
    let z = zoned(int(&args[0]), text(&args[3]))?;
    let n = int(&args[1]);
    let u = unit(text(&args[2]))?;
    let span: Span = match u {
        Unit::Millisecond => n.milliseconds(),
        Unit::Second => n.seconds(),
        Unit::Minute => n.minutes(),
        Unit::Hour => n.hours(),
        Unit::Day => n.days(),
        Unit::Week => n.weeks(),
        Unit::Month => n.months(),
        _ => n.years(),
    };
    let later = z
        .checked_add(span)
        .map_err(|e| fail(format!("time_add: {e}")))?;
    Ok(Value::Int(later.timestamp().as_millisecond()))
}

/// `time_diff(from, to, unit, tz)`: whole units from `from` to `to`,
/// rounded toward zero; negative when `to` is earlier. Calendar units
/// count in `tz`: from January 31 to February 28 is 0 months.
fn time_diff(_: &mut Ctx, args: Vec<Value>) -> Result {
    let (from, to) = (int(&args[0]), int(&args[1]));
    let u = unit(text(&args[2]))?;
    let exact = |per: i64| Ok(Value::Int((to - from) / per));
    match u {
        Unit::Millisecond => exact(1),
        Unit::Second => exact(1000),
        Unit::Minute => exact(60_000),
        Unit::Hour => exact(3_600_000),
        _ => {
            let tz = text(&args[3]);
            let (a, b) = (zoned(from, tz)?, zoned(to, tz)?);
            let span = a
                .until((u, &b))
                .map_err(|e| fail(format!("time_diff: {e}")))?;
            Ok(Value::Int(match u {
                Unit::Day => span.get_days() as i64,
                Unit::Week => span.get_weeks() as i64,
                Unit::Month => span.get_months() as i64,
                _ => span.get_years() as i64,
            }))
        }
    }
}

/// `duration_text(ms)`: `1h 2m 3s 500ms`, for logs and pages.
fn duration_text(_: &mut Ctx, args: Vec<Value>) -> Result {
    let d = SignedDuration::from_millis(int(&args[0]));
    Ok(string(format!("{d:#}")))
}

/// The name of the machine's time zone: `America/Lima`.
fn local_zone(_: &mut Ctx, _: Vec<Value>) -> Result {
    let tz = TimeZone::system();
    Ok(string(tz.iana_name().unwrap_or("UTC")))
}

pub fn add(lib: &mut Library) {
    lib.func("time_ms() int", time_ms)
        .func("rfc3339(ms int, zone string) string", rfc3339)
        .func("rfc3339_parse(s string) int", rfc3339_parse)
        .func(
            "time_format(ms int, format string, zone string) string",
            time_format,
        )
        .func(
            "time_parse(s string, format string, zone string) int",
            time_parse,
        )
        .func("time_offset(ms int, zone string) int", time_offset)
        .func(
            "time_add(ms int, n int, unit string, zone string) int",
            time_add,
        )
        .func(
            "time_diff(from int, to int, unit string, zone string) int",
            time_diff,
        )
        .func("duration_text(ms int) string", duration_text)
        .func("local_zone() string", local_zone);
}
