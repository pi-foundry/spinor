//! JSON, mapped to Spine's own types.
//!
//! `json_encode(x)` writes any value that has a JSON form: numbers,
//! strings, chars (as one-character strings), bools, `nil` (`null`), lists,
//! sets and tuples (arrays), dicts (objects; keys become strings) and
//! structs (objects, fields in their declared order). Channels and handles
//! have no JSON form and throw.
//!
//! `json_decode(s)` reads into the type the program asks for, as in
//! `Person p = json_decode(s);`. Missing struct fields get their zero
//! value, extra ones are ignored, `null` fits only an optional type, and a
//! number must fit: an `int` takes only whole numbers in the 64-bit range,
//! a `float` takes any number (big integers lose digits, as in JavaScript).
//! Errors throw `Error` with area `"json"`, naming where in the document
//! the problem is (`$.items[2].name`).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde_json::{Map, Number, Value as Json};
use spine::ast::Type;
use spine::native::{Ctx, Library, NativeError};
use spine::value::{Key, Value};

type Result = std::result::Result<Value, NativeError>;

fn fail(msg: impl Into<String>) -> NativeError {
    NativeError::new("json", msg)
}

/// The JSON form of a Spine value.
pub(crate) fn to_json(v: &Value) -> std::result::Result<Json, String> {
    Ok(match v {
        Value::Int(n) => Json::from(*n),
        Value::Float(x) => {
            Json::Number(Number::from_f64(*x).ok_or_else(|| format!("{x} has no JSON form"))?)
        }
        Value::Char(c) => Json::String(c.to_string()),
        Value::Bool(b) => Json::Bool(*b),
        Value::Str(s) => Json::String(s.to_string()),
        Value::Nil => Json::Null,
        Value::List(items) => Json::Array(items.iter().map(to_json).collect::<Result2<_>>()?),
        Value::Tuple(items) => Json::Array(items.iter().map(to_json).collect::<Result2<_>>()?),
        Value::Set(items) => Json::Array(
            items
                .iter()
                .map(|k| to_json(&k.0))
                .collect::<Result2<_>>()?,
        ),
        Value::Dict(entries) => {
            let mut map = Map::new();
            for (k, v) in entries.iter() {
                let key = match &k.0 {
                    Value::Str(s) => s.to_string(),
                    Value::Int(_) | Value::Char(_) | Value::Bool(_) => k.0.to_string(),
                    other => {
                        return Err(format!(
                            "a dict with {} keys has no JSON form (keys must be strings, ints, chars or bools)",
                            other.type_name()
                        ));
                    }
                };
                map.insert(key, to_json(v)?);
            }
            Json::Object(map)
        }
        Value::Struct(info, fields) => {
            let mut map = Map::new();
            for (name, v) in info.fields.iter().zip(fields) {
                map.insert(name.clone(), to_json(v)?);
            }
            Json::Object(map)
        }
        Value::Chan(_) => return Err("a channel has no JSON form".into()),
        Value::Func(_) => return Err("a function has no JSON form".into()),
        Value::Handle(h) => return Err(format!("a {} has no JSON form", h.kind)),
        Value::Caught(_) => return Err("this value has no JSON form".into()),
    })
}

type Result2<T> = std::result::Result<T, String>;

fn describe(j: &Json) -> &'static str {
    match j {
        Json::Null => "null",
        Json::Bool(_) => "a bool",
        Json::Number(n) if n.is_i64() || n.is_u64() => "a whole number",
        Json::Number(_) => "a number",
        Json::String(_) => "a string",
        Json::Array(_) => "an array",
        Json::Object(_) => "an object",
    }
}

fn type_name(t: &Type) -> String {
    t.to_string()
}

/// Read `j` as a value of type `ty`. `at` is the place in the document,
/// for error messages.
pub(crate) fn from_json(ctx: &Ctx, j: &Json, ty: &Type, at: &str) -> Result2<Value> {
    let wrong = || {
        let name = type_name(ty);
        format!(
            "{at}: expected {} {name}, found {}",
            article(&name),
            describe(j)
        )
    };
    Ok(match (ty, j) {
        (Type::Optional(_), Json::Null) => Value::Nil,
        (Type::Optional(inner), _) => from_json(ctx, j, inner, at)?,
        (Type::Int, Json::Number(n)) => match n.as_i64() {
            Some(n) => Value::Int(n),
            None if n.is_u64() || n.as_f64().is_some_and(|x| x.fract() == 0.0) => {
                return Err(format!("{at}: {n} is too large for an int"));
            }
            None => {
                return Err(format!(
                    "{at}: {n} is not a whole number, so it does not fit an int"
                ));
            }
        },
        (Type::Float, Json::Number(n)) => Value::Float(n.as_f64().ok_or_else(wrong)?),
        (Type::Bool, Json::Bool(b)) => Value::Bool(*b),
        (Type::Str, Json::String(s)) => Value::Str(s.as_str().into()),
        (Type::Char, Json::String(s)) => {
            let mut chars = s.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) => Value::Char(c),
                _ => return Err(format!("{at}: a char needs a string of one character")),
            }
        }
        (Type::List(t), Json::Array(items)) => Value::List(Arc::new(
            items
                .iter()
                .enumerate()
                .map(|(i, j)| from_json(ctx, j, t, &format!("{at}[{i}]")))
                .collect::<Result2<_>>()?,
        )),
        (Type::Set(t), Json::Array(items)) => {
            let mut set = BTreeSet::new();
            for (i, j) in items.iter().enumerate() {
                set.insert(Key(from_json(ctx, j, t, &format!("{at}[{i}]"))?));
            }
            Value::Set(Arc::new(set))
        }
        (Type::Tuple(types), Json::Array(items)) => {
            if items.len() != types.len() {
                return Err(format!(
                    "{at}: expected an array of {} items for {}, found {}",
                    types.len(),
                    type_name(ty),
                    items.len()
                ));
            }
            Value::Tuple(
                items
                    .iter()
                    .zip(types)
                    .enumerate()
                    .map(|(i, (j, t))| from_json(ctx, j, t, &format!("{at}[{i}]")))
                    .collect::<Result2<_>>()?,
            )
        }
        (Type::Dict(k, v), Json::Object(map)) => {
            let mut dict = BTreeMap::new();
            for (name, j) in map {
                let key = match &**k {
                    Type::Str => Value::Str(name.as_str().into()),
                    Type::Int => Value::Int(
                        name.parse()
                            .map_err(|_| format!("{at}: the key {name:?} is not a whole number"))?,
                    ),
                    other => {
                        return Err(format!(
                            "{at}: JSON object keys can fill a dict with string or int keys, not {}",
                            type_name(other)
                        ));
                    }
                };
                dict.insert(Key(key), from_json(ctx, j, v, &format!("{at}.{name}"))?);
            }
            Value::Dict(Arc::new(dict))
        }
        (Type::Struct(name), Json::Object(map)) => {
            let Some((info, types)) = ctx.struct_type(name) else {
                return Err(format!("{at}: a {name} has no JSON form"));
            };
            let mut fields = Vec::with_capacity(types.len());
            for (field, t) in info.fields.iter().zip(types) {
                let place = format!("{at}.{field}");
                fields.push(match map.get(field) {
                    Some(j) => from_json(ctx, j, t, &place)?,
                    None => ctx.zero(t).ok_or_else(|| {
                        format!("{place} is missing, and {} has no zero value", type_name(t))
                    })?,
                });
            }
            Value::Struct(Arc::clone(info), fields)
        }
        (Type::Struct(name), _) if ctx.struct_type(name).is_none() => {
            return Err(format!("{at}: a {name} has no JSON form"));
        }
        (Type::Chan(_), _) => return Err(format!("{at}: a channel has no JSON form")),
        _ => return Err(wrong()),
    })
}

fn article(word: &str) -> &'static str {
    match word.chars().next() {
        Some('a' | 'e' | 'i' | 'o' | 'u') => "an",
        _ => "a",
    }
}

fn json_encode(_: &mut Ctx, args: Vec<Value>) -> Result {
    let j = to_json(&args[0]).map_err(|e| fail(format!("json_encode: {e}")))?;
    Ok(Value::Str(j.to_string().into()))
}

fn json_pretty(_: &mut Ctx, args: Vec<Value>) -> Result {
    let j = to_json(&args[0]).map_err(|e| fail(format!("json_pretty: {e}")))?;
    let text = serde_json::to_string_pretty(&j).expect("a JSON value always prints");
    Ok(Value::Str(text.into()))
}

fn json_decode(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    let Value::Str(text) = &args[0] else {
        unreachable!("json_decode takes a string")
    };
    let ty = ctx
        .ret_type()
        .cloned()
        .expect("the checker gives json_decode its result type");
    let j: Json = serde_json::from_str(text).map_err(|e| fail(format!("bad JSON: {e}")))?;
    from_json(ctx, &j, &ty, "$").map_err(fail)
}

fn json_valid(_: &mut Ctx, args: Vec<Value>) -> Result {
    let Value::Str(text) = &args[0] else {
        unreachable!("json_valid takes a string")
    };
    Ok(Value::Bool(serde_json::from_str::<Json>(text).is_ok()))
}

pub fn add(lib: &mut Library) {
    lib.func("json_encode(x T) string", json_encode)
        .func("json_pretty(x T) string", json_pretty)
        .func("json_decode(s string) T", json_decode)
        .func("json_valid(s string) bool", json_valid);
}
