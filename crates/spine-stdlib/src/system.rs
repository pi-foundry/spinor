//! `<stdlib.h>` and `<time.h>`: numbers from text, `rand`, `exit`, the
//! environment and the command line, and times. Times are Unix seconds in
//! an `int`; `localtime` fills the prelude's `struct Tm`, with C's field
//! names. The time conversions call the system C library, so they follow
//! the `TZ` setting as C programs do.

use std::ffi::CString;
use std::time::{SystemTime, UNIX_EPOCH};

use spine::native::{Ctx, Library, NativeError};
use spine::value::Value;

type Result = std::result::Result<Value, NativeError>;

const PRELUDE: &str = "
struct Tm {
    int tm_sec;
    int tm_min;
    int tm_hour;
    int tm_mday;
    int tm_mon;
    int tm_year;
    int tm_wday;
    int tm_yday;
    int tm_isdst;
}
";

const TM_FIELDS: [&str; 9] = [
    "tm_sec", "tm_min", "tm_hour", "tm_mday", "tm_mon", "tm_year", "tm_wday", "tm_yday", "tm_isdst",
];

fn int(v: &Value) -> i64 {
    match v {
        Value::Int(n) => *n,
        other => unreachable!("expected an int, got a {}", other.type_name()),
    }
}

fn text(v: &Value) -> &str {
    match v {
        Value::Str(s) => s,
        other => unreachable!("expected a string, got a {}", other.type_name()),
    }
}

/// A C string of `s`, cut at the first NUL, where C would stop reading.
fn c_string(s: &str) -> CString {
    let end = s.find('\0').unwrap_or(s.len());
    CString::new(&s[..end]).expect("no NUL left")
}

// Numbers from text.

/// `atoi`: optional spaces and sign, then digits; 0 if none. Too large a
/// number gives the largest int, as `strtol` does in C.
fn atoi(_: &mut Ctx, args: Vec<Value>) -> Result {
    let s = text(&args[0]).trim_start_matches(|c: char| c.is_ascii_whitespace());
    let (negative, digits) = match s.as_bytes().first() {
        Some(b'-') => (true, &s[1..]),
        Some(b'+') => (false, &s[1..]),
        _ => (false, s),
    };
    let mut n: i64 = 0;
    for d in digits.bytes().take_while(u8::is_ascii_digit) {
        let d = i64::from(d - b'0');
        n = match n.checked_mul(10).and_then(|n| {
            if negative {
                n.checked_sub(d)
            } else {
                n.checked_add(d)
            }
        }) {
            Some(n) => n,
            None => return Ok(Value::Int(if negative { i64::MIN } else { i64::MAX })),
        };
    }
    Ok(Value::Int(n))
}

/// `atof`: the C library's own `strtod`, so every form C reads (`1e3`,
/// `0x1p4`, `inf`) reads the same; 0 if there is no number.
fn atof(_: &mut Ctx, args: Vec<Value>) -> Result {
    let s = c_string(text(&args[0]));
    // SAFETY: `s` is a valid NUL-terminated string, and a null end pointer is allowed.
    let x = unsafe { libc::strtod(s.as_ptr(), std::ptr::null_mut()) };
    Ok(Value::Float(x))
}

/// `strtol(s, base)`: the whole of `s` (spaces around it allowed) must be
/// a number in `base`, 2 to 36, or 0 to read C's prefixes (`0x`, `0`).
fn strtol(_: &mut Ctx, args: Vec<Value>) -> Result {
    let s = text(&args[0]);
    let base = int(&args[1]);
    parse_int(s, base)
        .map(Value::Int)
        .map_err(|msg| NativeError::new("strtol", msg))
}

fn parse_int(s: &str, base: i64) -> std::result::Result<i64, String> {
    if base != 0 && !(2..=36).contains(&base) {
        return Err(format!("the base must be 0 or 2 to 36, not {base}"));
    }
    let t = s.trim_matches(|c: char| c.is_ascii_whitespace());
    let (negative, t) = match t.as_bytes().first() {
        Some(b'-') => (true, &t[1..]),
        Some(b'+') => (false, &t[1..]),
        _ => (false, t),
    };
    let hex_prefix = t.len() > 2 && (t.starts_with("0x") || t.starts_with("0X"));
    let (base, digits) = match base {
        0 if hex_prefix => (16, &t[2..]),
        0 if t.len() > 1 && t.starts_with('0') => (8, &t[1..]),
        0 => (10, t),
        16 if hex_prefix => (16, &t[2..]),
        b => (b as u32, t),
    };
    if digits.is_empty() {
        return Err(format!("{s:?} is not a number"));
    }
    let mut n: i128 = 0;
    for c in digits.chars() {
        let Some(d) = c.to_digit(base) else {
            return Err(format!("{s:?} is not a number in base {base}"));
        };
        n = n * i128::from(base) + i128::from(d);
        if n > i128::from(i64::MAX) + 1 {
            return Err(format!("{s:?} is too large for an int"));
        }
    }
    let n = if negative { -n } else { n };
    i64::try_from(n).map_err(|_| format!("{s:?} is too large for an int"))
}

// Integer arithmetic.

fn abs(_: &mut Ctx, args: Vec<Value>) -> Result {
    let n = int(&args[0]);
    n.checked_abs()
        .map(Value::Int)
        .ok_or_else(|| NativeError::new("math", "the smallest int has no positive counterpart"))
}

/// `div(a, b)`: the quotient and the remainder, rounded toward zero as `/`
/// and `%` are.
fn div(_: &mut Ctx, args: Vec<Value>) -> Result {
    let (a, b) = (int(&args[0]), int(&args[1]));
    if b == 0 {
        return Err(NativeError::new("math", "division by zero"));
    }
    Ok(Value::Tuple(vec![
        Value::Int(a.wrapping_div(b)),
        Value::Int(a.wrapping_rem(b)),
    ]))
}

// Random numbers: the C standard's sample generator, so a seed gives the
// same numbers everywhere: 0 to 32767 (C's `RAND_MAX`). Each run starts
// with seed 1, as C does.

struct Seed(u32);

impl Default for Seed {
    fn default() -> Self {
        Seed(1)
    }
}

fn rand(ctx: &mut Ctx, _: Vec<Value>) -> Result {
    let n = ctx.with_state(|seed: &mut Seed| {
        seed.0 = seed.0.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (seed.0 / 65_536) % 32_768
    });
    Ok(Value::Int(i64::from(n)))
}

fn srand(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    let seed = int(&args[0]) as u32;
    ctx.with_state(|s: &mut Seed| s.0 = seed);
    Ok(Value::Nil)
}

// The program and its surroundings.

fn exit(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    let code = int(&args[0]);
    flush(ctx);
    ctx.exit(code as i32)
}

/// `abort()`: ends the program at once with exit code 134, as a C program
/// killed by `SIGABRT` reports to the shell.
fn abort(ctx: &mut Ctx, _: Vec<Value>) -> Result {
    flush(ctx);
    ctx.exit(134)
}

fn flush(ctx: &Ctx) {
    let mut out = ctx.out().lock().unwrap_or_else(|e| e.into_inner());
    let _ = out.flush();
}

fn getenv(_: &mut Ctx, args: Vec<Value>) -> Result {
    Ok(match std::env::var_os(text(&args[0])) {
        Some(v) => Value::Str(v.to_string_lossy().as_ref().into()),
        None => Value::Nil,
    })
}

fn argc(ctx: &mut Ctx, _: Vec<Value>) -> Result {
    Ok(Value::Int(ctx.args().len() as i64))
}

fn argv(ctx: &mut Ctx, _: Vec<Value>) -> Result {
    let list = ctx
        .args()
        .iter()
        .map(|a| Value::Str(a.as_str().into()))
        .collect();
    Ok(Value::List(std::sync::Arc::new(list)))
}

// Time.

fn time(_: &mut Ctx, _: Vec<Value>) -> Result {
    let secs = match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_secs() as i64,
        Err(e) => -(e.duration().as_secs() as i64),
    };
    Ok(Value::Int(secs))
}

/// `clock()`: processor time used, in `CLOCKS_PER_SEC` units (a million
/// on POSIX systems).
fn clock(_: &mut Ctx, _: Vec<Value>) -> Result {
    // SAFETY: a zeroed `timespec` is valid for `clock_gettime` to fill.
    let mut ts: libc::timespec = unsafe { std::mem::zeroed() };
    // SAFETY: `ts` is a live `timespec`.
    unsafe { libc::clock_gettime(libc::CLOCK_PROCESS_CPUTIME_ID, &mut ts) };
    Ok(Value::Int(
        ts.tv_sec as i64 * 1_000_000 + ts.tv_nsec as i64 / 1_000,
    ))
}

fn difftime(_: &mut Ctx, args: Vec<Value>) -> Result {
    Ok(Value::Float(int(&args[0]) as f64 - int(&args[1]) as f64))
}

fn localtime(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    let t = int(&args[0]) as libc::time_t;
    // SAFETY: a zeroed `tm` is a valid value for `localtime_r` to fill.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    // SAFETY: both pointers point to live values of the right types.
    if unsafe { libc::localtime_r(&t, &mut tm) }.is_null() {
        return Err(NativeError::new(
            "time",
            format!("{} is out of range", int(&args[0])),
        ));
    }
    Ok(tm_value(ctx, &tm))
}

/// `mktime(tm)`: back to seconds. Fields out of range are carried over,
/// as in C: `tm_mday` 32 of January is the 1st of February.
fn mktime(_: &mut Ctx, args: Vec<Value>) -> Result {
    let mut tm = c_tm(&args[0]);
    // SAFETY: `tm` is a live, fully initialised value.
    let t = unsafe { libc::mktime(&mut tm) };
    if t == -1 && !(tm.tm_year == 69 && tm.tm_mon == 11 && tm.tm_mday == 31) {
        return Err(NativeError::new("time", "the date is out of range"));
    }
    Ok(Value::Int(t as i64))
}

/// `strftime(format, tm)`: the C library's own, with its `%` codes.
fn strftime(_: &mut Ctx, args: Vec<Value>) -> Result {
    let format = text(&args[0]);
    if format.is_empty() {
        return Ok(Value::Str("".into()));
    }
    let c_format = c_string(format);
    let mut tm = c_tm(&args[1]);
    // `mktime` fills in the time zone fields that `%Z` and `%z` read.
    // SAFETY: `tm` is a live, fully initialised value.
    unsafe { libc::mktime(&mut tm) };
    let mut size = 256;
    while size <= 1 << 16 {
        let mut buf = vec![0u8; size];
        // SAFETY: `buf` has `size` writable bytes, and the format and `tm` are valid.
        let n = unsafe { libc::strftime(buf.as_mut_ptr().cast(), size, c_format.as_ptr(), &tm) };
        if n > 0 {
            buf.truncate(n);
            return Ok(Value::Str(String::from_utf8_lossy(&buf).as_ref().into()));
        }
        size *= 4;
    }
    // Every code gave nothing (or the text is huge): C gives "" too.
    Ok(Value::Str("".into()))
}

fn tm_value(ctx: &Ctx, tm: &libc::tm) -> Value {
    let fields = [
        tm.tm_sec,
        tm.tm_min,
        tm.tm_hour,
        tm.tm_mday,
        tm.tm_mon,
        tm.tm_year,
        tm.tm_wday,
        tm.tm_yday,
        tm.tm_isdst,
    ];
    ctx.new_struct(
        "Tm",
        fields.iter().map(|&n| Value::Int(i64::from(n))).collect(),
    )
}

fn c_tm(v: &Value) -> libc::tm {
    let Value::Struct(info, fields) = v else {
        unreachable!("expected a Tm, got a {}", v.type_name())
    };
    let get = |name: &str| -> libc::c_int {
        let i = info
            .fields
            .iter()
            .position(|f| f == name)
            .expect("Tm has every field");
        let n = int(&fields[i]);
        n.clamp(libc::c_int::MIN.into(), libc::c_int::MAX.into()) as libc::c_int
    };
    debug_assert!(TM_FIELDS.iter().all(|f| info.fields.iter().any(|g| g == f)));
    // SAFETY: a zeroed `tm` is valid; the fields C reads are set below.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    tm.tm_sec = get("tm_sec");
    tm.tm_min = get("tm_min");
    tm.tm_hour = get("tm_hour");
    tm.tm_mday = get("tm_mday");
    tm.tm_mon = get("tm_mon");
    tm.tm_year = get("tm_year");
    tm.tm_wday = get("tm_wday");
    tm.tm_yday = get("tm_yday");
    tm.tm_isdst = get("tm_isdst");
    tm
}

fn rand_max(_: &mut Ctx) -> Value {
    Value::Int(32767)
}

fn clocks_per_sec(_: &mut Ctx) -> Value {
    Value::Int(1_000_000)
}

pub fn add(lib: &mut Library) {
    lib.prelude(PRELUDE)
        .constant("int RAND_MAX", rand_max)
        .constant("int CLOCKS_PER_SEC", clocks_per_sec)
        .func("atoi(s string) int", atoi)
        .func("atof(s string) float", atof)
        .func("strtol(s string, base int) int", strtol)
        .func("abs(n int) int", abs)
        .func("div(a int, b int) (int, int)", div)
        .func("rand() int", rand)
        .func("srand(seed int)", srand)
        .func("exit(code int)", exit)
        .func("abort()", abort)
        .func("getenv(name string) string?", getenv)
        .func("argc() int", argc)
        .func("argv() list string", argv)
        .func("time() int", time)
        .func("clock() int", clock)
        .func("difftime(end int, start int) float", difftime)
        .func("localtime(t int) Tm", localtime)
        .func("mktime(tm Tm) int", mktime)
        .func("strftime(format string, tm Tm) string", strftime);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strtol_reads_whole_numbers_only() {
        assert_eq!(parse_int(" 42 ", 10), Ok(42));
        assert_eq!(parse_int("-ff", 16), Ok(-255));
        assert_eq!(parse_int("0x1F", 16), Ok(31));
        assert_eq!(parse_int("0x1F", 0), Ok(31));
        assert_eq!(parse_int("017", 0), Ok(15));
        assert_eq!(parse_int("0", 0), Ok(0));
        assert_eq!(parse_int("zz", 36), Ok(1295));
        assert_eq!(parse_int("-9223372036854775808", 10), Ok(i64::MIN));
        assert!(
            parse_int("9223372036854775808", 10)
                .unwrap_err()
                .contains("too large")
        );
        assert!(parse_int("12a", 10).unwrap_err().contains("base 10"));
        assert!(parse_int("", 10).is_err());
        assert!(parse_int("-", 10).is_err());
        assert!(parse_int("1", 1).unwrap_err().contains("base"));
    }
}
