//! `<string.h>` and `<ctype.h>`, plus seven PHP picks. Strings are values,
//! so nothing changes a string in place: `strcat` and the others return a
//! new one. Positions count characters, not bytes, and start at 0.
//!
//! The character tests and case changes know letters beyond ASCII, so `ñ`
//! is a letter and `toupper("señor")` is `"SEÑOR"`. `isdigit` is `0` to `9`
//! only, as in C.

use std::cmp::Ordering;
use std::sync::Arc;

use spine::ast::Type;
use spine::native::{ArgInfo, Ctx, Library, NativeError};
use spine::value::Value;

type Result = std::result::Result<Value, NativeError>;

fn text(v: &Value) -> &str {
    match v {
        Value::Str(s) => s,
        other => unreachable!("expected a string, got a {}", other.type_name()),
    }
}

fn int(v: &Value) -> i64 {
    match v {
        Value::Int(n) => *n,
        other => unreachable!("expected an int, got a {}", other.type_name()),
    }
}

fn ch(v: &Value) -> char {
    match v {
        Value::Char(c) => *c,
        other => unreachable!("expected a char, got a {}", other.type_name()),
    }
}

fn string(s: impl AsRef<str>) -> Value {
    Value::Str(s.as_ref().into())
}

/// A position, or `nil`.
fn position(p: Option<usize>) -> Value {
    p.map_or(Value::Nil, |p| Value::Int(p as i64))
}

/// The character position of a byte offset in `s`.
fn char_pos(s: &str, byte: usize) -> usize {
    s[..byte].chars().count()
}

fn strlen(_: &mut Ctx, args: Vec<Value>) -> Result {
    Ok(Value::Int(text(&args[0]).chars().count() as i64))
}

/// C's answer: the difference of the first characters that differ, where
/// the end of the shorter string counts as 0. Below, at or above 0.
fn compare(a: impl Iterator<Item = char>, mut b: impl Iterator<Item = char>) -> i64 {
    for x in a {
        match b.next() {
            Some(y) if x == y => {}
            Some(y) => return i64::from(u32::from(x)) - i64::from(u32::from(y)),
            None => return i64::from(u32::from(x)),
        }
    }
    b.next().map_or(0, |y| -i64::from(u32::from(y)))
}

fn strcmp(_: &mut Ctx, args: Vec<Value>) -> Result {
    Ok(Value::Int(compare(
        text(&args[0]).chars(),
        text(&args[1]).chars(),
    )))
}

fn strncmp(_: &mut Ctx, args: Vec<Value>) -> Result {
    let n = int(&args[2]);
    let n = usize::try_from(n).map_err(|_| {
        NativeError::new(
            "string",
            format!("strncmp needs a count of 0 or more, not {n}"),
        )
    })?;
    Ok(Value::Int(compare(
        text(&args[0]).chars().take(n),
        text(&args[1]).chars().take(n),
    )))
}

fn strchr(_: &mut Ctx, args: Vec<Value>) -> Result {
    Ok(position(
        text(&args[0]).chars().position(|c| c == ch(&args[1])),
    ))
}

fn strrchr(_: &mut Ctx, args: Vec<Value>) -> Result {
    let s = text(&args[0]);
    Ok(position(s.rfind(ch(&args[1])).map(|b| char_pos(s, b))))
}

fn strstr(_: &mut Ctx, args: Vec<Value>) -> Result {
    let s = text(&args[0]);
    Ok(position(s.find(text(&args[1])).map(|b| char_pos(s, b))))
}

fn strcat(_: &mut Ctx, args: Vec<Value>) -> Result {
    Ok(string(format!("{}{}", text(&args[0]), text(&args[1]))))
}

/// One character's upper or lower case, or the character itself when the
/// case is more than one character (`ß` upper-cased is `SS`).
fn one(mut cased: impl Iterator<Item = char>, c: char) -> char {
    match (cased.next(), cased.next()) {
        (Some(x), None) => x,
        _ => c,
    }
}

fn toupper(_: &mut Ctx, args: Vec<Value>) -> Result {
    Ok(match &args[0] {
        Value::Char(c) => Value::Char(one(c.to_uppercase(), *c)),
        Value::Str(s) => string(s.to_uppercase()),
        other => unreachable!("toupper got a {}", other.type_name()),
    })
}

fn tolower(_: &mut Ctx, args: Vec<Value>) -> Result {
    Ok(match &args[0] {
        Value::Char(c) => Value::Char(one(c.to_lowercase(), *c)),
        Value::Str(s) => string(s.to_lowercase()),
        other => unreachable!("tolower got a {}", other.type_name()),
    })
}

/// `toupper` and `tolower` take a char or a string.
fn char_or_string(name: &str, args: &[ArgInfo]) -> std::result::Result<(), String> {
    match args.first().map(|a| &a.ty) {
        Some(Type::Char | Type::Str) | None => Ok(()),
        Some(ty) => Err(format!(
            "`{name}` takes a char or a string, found {}",
            spine::format::article(ty)
        )),
    }
}

fn toupper_check(args: &[ArgInfo]) -> std::result::Result<(), String> {
    char_or_string("toupper", args)
}

fn tolower_check(args: &[ArgInfo]) -> std::result::Result<(), String> {
    char_or_string("tolower", args)
}

macro_rules! class {
    ($($name:ident => $test:expr),* $(,)?) => {
        $(
            fn $name(_: &mut Ctx, args: Vec<Value>) -> Result {
                let test: fn(char) -> bool = $test;
                Ok(Value::Bool(test(ch(&args[0]))))
            }
        )*
    };
}

class! {
    isdigit => |c| c.is_ascii_digit(),
    isalpha => char::is_alphabetic,
    isalnum => |c| c.is_alphabetic() || c.is_ascii_digit(),
    isspace => char::is_whitespace,
    isupper => char::is_uppercase,
    islower => char::is_lowercase,
}

/// `substr(s, start, length)`, as in PHP: a negative start counts from
/// the end, and a negative length leaves that many characters off the end.
fn substr(_: &mut Ctx, args: Vec<Value>) -> Result {
    let chars: Vec<char> = text(&args[0]).chars().collect();
    let len = chars.len() as i64;
    let (start, length) = (int(&args[1]), int(&args[2]));
    let from = if start < 0 {
        (len + start).max(0)
    } else {
        start.min(len)
    };
    let to = if length < 0 {
        len + length
    } else {
        from.saturating_add(length).min(len)
    };
    if to <= from {
        return Ok(string(""));
    }
    Ok(string(
        chars[from as usize..to as usize].iter().collect::<String>(),
    ))
}

fn str_replace(_: &mut Ctx, args: Vec<Value>) -> Result {
    let (search, with, s) = (text(&args[0]), text(&args[1]), text(&args[2]));
    if search.is_empty() {
        return Ok(string(s));
    }
    Ok(string(s.replace(search, with)))
}

fn str_repeat(_: &mut Ctx, args: Vec<Value>) -> Result {
    let (s, n) = (text(&args[0]), int(&args[1]));
    let n = usize::try_from(n).map_err(|_| {
        NativeError::new(
            "string",
            format!("str_repeat needs a count of 0 or more, not {n}"),
        )
    })?;
    if s.len().saturating_mul(n) > 1 << 30 {
        return Err(NativeError::new(
            "string",
            "str_repeat would make a string over 1 GiB",
        ));
    }
    Ok(string(s.repeat(n)))
}

/// `str_pad(s, width, pad)`: pads on the right to `width` characters with
/// `pad` repeated (cut to fit); a negative width pads on the left.
fn str_pad(_: &mut Ctx, args: Vec<Value>) -> Result {
    let (s, width, pad) = (text(&args[0]), int(&args[1]), text(&args[2]));
    if pad.is_empty() {
        return Err(NativeError::new(
            "string",
            "str_pad needs a pad string that is not empty",
        ));
    }
    let have = s.chars().count();
    let want = width.unsigned_abs().min(1 << 30) as usize;
    if want <= have {
        return Ok(string(s));
    }
    let fill: String = pad.chars().cycle().take(want - have).collect();
    Ok(string(match width.cmp(&0) {
        Ordering::Less => fill + s,
        _ => format!("{s}{fill}"),
    }))
}

/// `trim(s)`: without spaces, tabs, newlines, `\r`, `\v` and NUL at both
/// ends, as in PHP.
fn trim(_: &mut Ctx, args: Vec<Value>) -> Result {
    Ok(string(
        text(&args[0]).trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B']),
    ))
}

fn explode(_: &mut Ctx, args: Vec<Value>) -> Result {
    let (sep, s) = (text(&args[0]), text(&args[1]));
    if sep.is_empty() {
        return Err(NativeError::new(
            "string",
            "explode needs a separator that is not empty",
        ));
    }
    Ok(Value::List(Arc::new(s.split(sep).map(string).collect())))
}

fn implode(_: &mut Ctx, args: Vec<Value>) -> Result {
    let sep = text(&args[0]);
    let Value::List(parts) = &args[1] else {
        unreachable!("implode takes a list")
    };
    let parts: Vec<&str> = parts.iter().map(text).collect();
    Ok(string(parts.join(sep)))
}

pub fn add(lib: &mut Library) {
    lib.func("strlen(s string) int", strlen)
        .func("strcmp(a string, b string) int", strcmp)
        .func("strncmp(a string, b string, n int) int", strncmp)
        .func("strchr(s string, c char) int?", strchr)
        .func("strrchr(s string, c char) int?", strrchr)
        .func("strstr(s string, part string) int?", strstr)
        .func("strcat(a string, b string) string", strcat)
        .func_checked("toupper(x T) T", toupper, Some(toupper_check))
        .func_checked("tolower(x T) T", tolower, Some(tolower_check))
        .func("isdigit(c char) bool", isdigit)
        .func("isalpha(c char) bool", isalpha)
        .func("isalnum(c char) bool", isalnum)
        .func("isspace(c char) bool", isspace)
        .func("isupper(c char) bool", isupper)
        .func("islower(c char) bool", islower)
        .func("substr(s string, start int, length int) string", substr)
        .func(
            "str_replace(search string, with string, s string) string",
            str_replace,
        )
        .func("str_repeat(s string, n int) string", str_repeat)
        .func("str_pad(s string, width int, pad string) string", str_pad)
        .func("trim(s string) string", trim)
        .func("explode(sep string, s string) list string", explode)
        .func("implode(sep string, parts list string) string", implode);
}
