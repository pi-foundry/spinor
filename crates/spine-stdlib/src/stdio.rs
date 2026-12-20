//! `<stdio.h>` without files: `printf`, `sprintf`, `scanf`, `sscanf`,
//! `putchar`, `getchar` and `puts`. (The `File` functions come with files
//! and directories.)
//!
//! When the format is a string literal, the checker reads it and matches
//! every conversion with its value, so `printf("%d", "x")` is a compile
//! error, not undefined behaviour.

use spine::input::{CharSource, StrSource};
use spine::native::{ArgInfo, Ctx, Library, NativeError};
use spine::value::Value;

use spine::format;

use crate::scan;

type Result = std::result::Result<Value, NativeError>;

fn text(v: &Value) -> &str {
    match v {
        Value::Str(s) => s,
        // The checker gives every `string` parameter a string.
        other => unreachable!("expected a string, got a {}", other.type_name()),
    }
}

/// Write to standard output (or wherever `print` writes).
fn write(ctx: &Ctx, text: &str) -> std::result::Result<(), NativeError> {
    let mut out = ctx.out().lock().unwrap_or_else(|e| e.into_inner());
    out.write_all(text.as_bytes())
        .and_then(|_| out.flush())
        .map_err(|e| NativeError::new("io", format!("cannot write output: {e}")))
}

fn printf(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    let out =
        format::sprintf(text(&args[0]), &args[1..]).map_err(|e| NativeError::new("printf", e))?;
    write(ctx, &out)?;
    Ok(Value::Int(out.len() as i64))
}

fn sprintf(_: &mut Ctx, args: Vec<Value>) -> Result {
    let out =
        format::sprintf(text(&args[0]), &args[1..]).map_err(|e| NativeError::new("sprintf", e))?;
    Ok(Value::Str(out.into()))
}

fn scanf(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    let result = {
        let mut input = ctx.input().lock();
        scan::scan(&mut *input, text(&args[0]), &args[1..])
    };
    let (count, stores) = result.map_err(|e| NativeError::new("scanf", e))?;
    for (i, value) in stores.into_iter().enumerate() {
        if let Some(value) = value {
            ctx.store(i + 1, value);
        }
    }
    Ok(Value::Int(count))
}

fn sscanf(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    let mut src = StrSource::new(text(&args[0]));
    let (count, stores) = scan::scan(&mut src, text(&args[1]), &args[2..])
        .map_err(|e| NativeError::new("sscanf", e))?;
    for (i, value) in stores.into_iter().enumerate() {
        if let Some(value) = value {
            ctx.store(i + 2, value);
        }
    }
    Ok(Value::Int(count))
}

fn putchar(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    let Value::Char(c) = args[0] else {
        unreachable!("putchar takes a char")
    };
    write(ctx, &c.to_string())?;
    Ok(Value::Int(i64::from(u32::from(c))))
}

fn getchar(ctx: &mut Ctx, _: Vec<Value>) -> Result {
    let c = ctx.input().lock().next_char();
    Ok(Value::Int(c.map_or(-1, |c| i64::from(u32::from(c)))))
}

fn puts(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    let line = format!("{}\n", text(&args[0]));
    write(ctx, &line)?;
    Ok(Value::Int(line.len() as i64))
}

/// "1 value", "2 values".
fn count(n: usize, noun: &str) -> String {
    if n == 1 {
        format!("1 {noun}")
    } else {
        format!("{n} {noun}s")
    }
}

/// "1 is", "2 are".
fn count_given(n: usize) -> String {
    if n == 1 {
        "1 is".into()
    } else {
        format!("{n} are")
    }
}

/// Check a printf-style call: the format is argument `at`.
pub(crate) fn check_printf(
    name: &str,
    args: &[ArgInfo],
    at: usize,
) -> std::result::Result<(), String> {
    let Some(fmt) = args.get(at).and_then(|a| a.literal.as_deref()) else {
        return Ok(());
    };
    let pieces = format::parse(fmt).map_err(|e| format!("`{name}`: {e}"))?;
    let wanted = format::wanted(&pieces);
    let values = &args[at + 1..];
    if wanted.len() != values.len() {
        return Err(format!(
            "`{name}`: the format takes {}, but {} given",
            count(wanted.len(), "value"),
            count_given(values.len())
        ));
    }
    for (i, ((conv, kind), value)) in wanted.iter().zip(values).enumerate() {
        format::suits(*kind, &value.ty)
            .map_err(|e| format!("`{name}`: `{conv}` (value {}) {e}", i + 1))?;
    }
    Ok(())
}

/// Check a scanf-style call: the format is argument `at`.
pub(crate) fn check_scanf(
    name: &str,
    args: &[ArgInfo],
    at: usize,
) -> std::result::Result<(), String> {
    let Some(fmt) = args.get(at).and_then(|a| a.literal.as_deref()) else {
        return Ok(());
    };
    let pieces = scan::parse(fmt).map_err(|e| format!("`{name}`: {e}"))?;
    let stored = scan::stored(&pieces);
    let vars = &args[at + 1..];
    if stored.len() != vars.len() {
        return Err(format!(
            "`{name}`: the format stores {}, but {} given",
            count(stored.len(), "value"),
            count_given(vars.len())
        ));
    }
    for (i, (spec, var)) in stored.iter().zip(vars).enumerate() {
        scan::suits(spec, &var.ty)
            .map_err(|e| format!("`{name}`: `%{}` (variable {}) {e}", spec.conv, i + 1))?;
    }
    Ok(())
}

fn printf_check(args: &[ArgInfo]) -> std::result::Result<(), String> {
    check_printf("printf", args, 0)
}

fn sprintf_check(args: &[ArgInfo]) -> std::result::Result<(), String> {
    check_printf("sprintf", args, 0)
}

fn scanf_check(args: &[ArgInfo]) -> std::result::Result<(), String> {
    check_scanf("scanf", args, 0)
}

fn sscanf_check(args: &[ArgInfo]) -> std::result::Result<(), String> {
    check_scanf("sscanf", args, 1)
}

fn eof(_: &mut Ctx) -> Value {
    Value::Int(-1)
}

pub fn add(lib: &mut Library) {
    lib.constant("int EOF", eof)
        .func_checked(
            "printf(format string, args ...any) int",
            printf,
            Some(printf_check),
        )
        .func_checked(
            "sprintf(format string, args ...any) string",
            sprintf,
            Some(sprintf_check),
        )
        .func_checked(
            "scanf(format string, vars ...&any) int",
            scanf,
            Some(scanf_check),
        )
        .func_checked(
            "sscanf(s string, format string, vars ...&any) int",
            sscanf,
            Some(sscanf_check),
        )
        .func("putchar(c char) int", putchar)
        .func("getchar() int", getchar)
        .func("puts(s string) int", puts);
}
