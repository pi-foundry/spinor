//! `<math.h>`: the C functions, on floats. Like C, a value outside a
//! function's domain gives NaN (`sqrt(-1)`) rather than an error.

use spine::native::{Ctx, Library, NativeError};
use spine::value::Value;

fn float(v: &Value) -> f64 {
    match v {
        Value::Float(x) => *x,
        // The checker converts every argument to a float first.
        other => unreachable!("math got a {}", other.type_name()),
    }
}

type Result = std::result::Result<Value, NativeError>;

macro_rules! unary {
    ($($name:ident => $f:expr),* $(,)?) => {
        $(
            fn $name(_: &mut Ctx, args: Vec<Value>) -> Result {
                let f: fn(f64) -> f64 = $f;
                Ok(Value::Float(f(float(&args[0]))))
            }
        )*
    };
}

macro_rules! binary {
    ($($name:ident => $f:expr),* $(,)?) => {
        $(
            fn $name(_: &mut Ctx, args: Vec<Value>) -> Result {
                let f: fn(f64, f64) -> f64 = $f;
                Ok(Value::Float(f(float(&args[0]), float(&args[1]))))
            }
        )*
    };
}

unary! {
    sqrt => f64::sqrt,
    exp => f64::exp,
    log => f64::ln,
    log10 => f64::log10,
    sin => f64::sin,
    cos => f64::cos,
    tan => f64::tan,
    asin => f64::asin,
    acos => f64::acos,
    atan => f64::atan,
    floor => f64::floor,
    ceil => f64::ceil,
    // C's round: halves away from zero.
    round => f64::round,
    fabs => f64::abs,
}

binary! {
    pow => f64::powf,
    atan2 => f64::atan2,
    // C's fmod: the remainder has the sign of x.
    fmod => |x, y| x % y,
    hypot => f64::hypot,
}

fn pi(_: &mut Ctx) -> Value {
    Value::Float(std::f64::consts::PI)
}

fn e(_: &mut Ctx) -> Value {
    Value::Float(std::f64::consts::E)
}

pub fn add(lib: &mut Library) {
    lib.constant("float M_PI", pi)
        .constant("float M_E", e)
        .func("sqrt(x float) float", sqrt)
        .func("pow(x float, y float) float", pow)
        .func("exp(x float) float", exp)
        .func("log(x float) float", log)
        .func("log10(x float) float", log10)
        .func("sin(x float) float", sin)
        .func("cos(x float) float", cos)
        .func("tan(x float) float", tan)
        .func("asin(x float) float", asin)
        .func("acos(x float) float", acos)
        .func("atan(x float) float", atan)
        .func("atan2(y float, x float) float", atan2)
        .func("floor(x float) float", floor)
        .func("ceil(x float) float", ceil)
        .func("round(x float) float", round)
        .func("fabs(x float) float", fabs)
        .func("fmod(x float, y float) float", fmod)
        .func("hypot(x float, y float) float", hypot);
}
