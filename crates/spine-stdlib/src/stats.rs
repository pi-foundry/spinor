//! Statistics on lists of numbers, with the statrs crate, and integer
//! helpers from num-integer.
//!
//! The list functions take a `list int` or a `list float` and return a
//! `float`. An empty list (or one item, for the sample variance) throws an
//! `Error` with area `"math"`, instead of giving NaN.

use num_integer::Integer;
use spine::ast::Type;
use spine::native::{ArgInfo, Ctx, Library, NativeError};
use spine::value::Value;
use statrs::statistics::{Data, OrderStatistics, Statistics};

type Result = std::result::Result<Value, NativeError>;

fn fail(msg: impl Into<String>) -> NativeError {
    NativeError::new("math", msg)
}

fn numbers(v: &Value) -> Vec<f64> {
    match v {
        Value::List(items) => items
            .iter()
            .map(|x| match x {
                Value::Int(n) => *n as f64,
                Value::Float(f) => *f,
                other => unreachable!("expected a number, got a {}", other.type_name()),
            })
            .collect(),
        other => unreachable!("expected a list, got a {}", other.type_name()),
    }
}

fn some(name: &str, xs: &[f64], least: usize) -> std::result::Result<(), NativeError> {
    if xs.len() < least {
        let what = if least == 1 {
            "an empty list"
        } else {
            "fewer than 2 numbers"
        };
        return Err(fail(format!("{name} of {what}")));
    }
    Ok(())
}

fn numeric_list(args: &[ArgInfo]) -> std::result::Result<(), String> {
    match args.first().map(|a| &a.ty) {
        Some(Type::List(t)) if matches!(**t, Type::Int | Type::Float) => Ok(()),
        Some(Type::List(t)) => Err(format!(
            "this needs a list of ints or floats, found a `list {t}`"
        )),
        _ => Ok(()),
    }
}

fn mean(_: &mut Ctx, args: Vec<Value>) -> Result {
    let xs = numbers(&args[0]);
    some("mean", &xs, 1)?;
    Ok(Value::Float(xs.iter().mean()))
}

fn median(_: &mut Ctx, args: Vec<Value>) -> Result {
    let xs = numbers(&args[0]);
    some("median", &xs, 1)?;
    Ok(Value::Float(Data::new(xs).median()))
}

/// The sample variance (divided by n - 1), as Python's
/// `statistics.variance`.
fn variance(_: &mut Ctx, args: Vec<Value>) -> Result {
    let xs = numbers(&args[0]);
    some("variance", &xs, 2)?;
    Ok(Value::Float(xs.iter().variance()))
}

fn stddev(_: &mut Ctx, args: Vec<Value>) -> Result {
    let xs = numbers(&args[0]);
    some("stddev", &xs, 2)?;
    Ok(Value::Float(xs.iter().std_dev()))
}

/// `percentile(xs, p)` for `p` from 0 to 100, between the data points as
/// statrs's quantile does (method R-8 of Hyndman and Fan).
fn percentile(_: &mut Ctx, args: Vec<Value>) -> Result {
    let xs = numbers(&args[0]);
    some("percentile", &xs, 1)?;
    let p = match args[1] {
        Value::Float(p) => p,
        Value::Int(p) => p as f64,
        _ => unreachable!("percentile takes a number"),
    };
    if !(0.0..=100.0).contains(&p) {
        return Err(fail(format!("percentile needs p from 0 to 100, not {p}")));
    }
    Ok(Value::Float(Data::new(xs).quantile(p / 100.0)))
}

fn gcd(_: &mut Ctx, args: Vec<Value>) -> Result {
    let (Value::Int(a), Value::Int(b)) = (&args[0], &args[1]) else {
        unreachable!("gcd takes two ints")
    };
    Ok(Value::Int(a.gcd(b)))
}

fn lcm(_: &mut Ctx, args: Vec<Value>) -> Result {
    let (Value::Int(a), Value::Int(b)) = (&args[0], &args[1]) else {
        unreachable!("lcm takes two ints")
    };
    let (a, b) = (*a, *b);
    if a == 0 || b == 0 {
        return Ok(Value::Int(0));
    }
    let g = a.gcd(&b);
    (a / g)
        .checked_mul(b)
        .map(|l| Value::Int(l.abs()))
        .ok_or_else(|| fail(format!("lcm({a}, {b}) does not fit in an int")))
}

pub fn add(lib: &mut Library) {
    lib.func_checked("mean(xs list T) float", mean, Some(numeric_list))
        .func_checked("median(xs list T) float", median, Some(numeric_list))
        .func_checked("variance(xs list T) float", variance, Some(numeric_list))
        .func_checked("stddev(xs list T) float", stddev, Some(numeric_list))
        .func_checked(
            "percentile(xs list T, p float) float",
            percentile,
            Some(numeric_list),
        )
        .func("gcd(a int, b int) int", gcd)
        .func("lcm(a int, b int) int", lcm);
}
