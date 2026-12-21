//! Python's list, dict and set helpers, on top of the language's `len`,
//! `append`, `has` and `delete`, and the functions that take a function
//! value (`map`, `filter`, `reduce`, `sort_by`, `any`, `all`). `sort`
//! replaces C's `qsort`. `insert`, `pop`, `sort`, `sort_by` and `reverse`
//! change a list variable in place, as `delete` does; the rest return new
//! values.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use spine::ast::Type;
use spine::native::{ArgInfo, Ctx, Library, NativeError};
use spine::value::{Key, Value};

type Result = std::result::Result<Value, NativeError>;

fn list(v: Value) -> Arc<Vec<Value>> {
    match v {
        Value::List(xs) => xs,
        other => unreachable!("expected a list, got a {}", other.type_name()),
    }
}

fn list_ref(v: &Value) -> &[Value] {
    match v {
        Value::List(xs) => xs,
        other => unreachable!("expected a list, got a {}", other.type_name()),
    }
}

fn dict(v: &Value) -> &BTreeMap<Key, Value> {
    match v {
        Value::Dict(d) => d,
        other => unreachable!("expected a dict, got a {}", other.type_name()),
    }
}

fn set(v: Value) -> Arc<BTreeSet<Key>> {
    match v {
        Value::Set(s) => s,
        other => unreachable!("expected a set, got a {}", other.type_name()),
    }
}

fn int(v: &Value) -> i64 {
    match v {
        Value::Int(n) => *n,
        other => unreachable!("expected an int, got a {}", other.type_name()),
    }
}

fn error(msg: impl Into<String>) -> NativeError {
    NativeError::new("list", msg)
}

/// The order `sort`, `min` and `max` use: the one dict keys and set
/// elements follow, plus floats (which cannot be keys), with NaN last.
fn order(a: &Value, b: &Value) -> Ordering {
    match (a, b) {
        (Value::Float(x), Value::Float(y)) => x.total_cmp(y),
        (Value::Tuple(x), Value::Tuple(y)) => x
            .iter()
            .zip(y)
            .map(|(p, q)| order(p, q))
            .find(|o| o.is_ne())
            .unwrap_or_else(|| x.len().cmp(&y.len())),
        _ => Key(a.clone()).cmp(&Key(b.clone())),
    }
}

// In place. Each stores the list back, also when it fails.

/// `insert(xs, i, x)`: `x` goes to position `i`, from 0 to `len(xs)`.
fn insert(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    let mut args = args.into_iter();
    let mut xs = list(args.next().expect("three arguments"));
    let i = int(&args.next().expect("three arguments"));
    let x = args.next().expect("three arguments");
    let len = xs.len();
    let result = match usize::try_from(i).ok().filter(|&i| i <= len) {
        Some(i) => {
            Arc::make_mut(&mut xs).insert(i, x);
            Ok(Value::Nil)
        }
        None => Err(error(format!(
            "insert at {i}, but the list has {len} elements (use 0 to {len})"
        ))),
    };
    ctx.store(0, Value::List(xs));
    result
}

/// `pop(xs)`: removes and returns the last element.
fn pop(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    let mut xs = list(args.into_iter().next().expect("one argument"));
    let last = Arc::make_mut(&mut xs).pop();
    ctx.store(0, Value::List(xs));
    last.ok_or_else(|| error("pop from an empty list"))
}

fn sort(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    let mut xs = list(args.into_iter().next().expect("one argument"));
    Arc::make_mut(&mut xs).sort_by(order);
    ctx.store(0, Value::List(xs));
    Ok(Value::Nil)
}

fn reverse(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    let mut xs = list(args.into_iter().next().expect("one argument"));
    Arc::make_mut(&mut xs).reverse();
    ctx.store(0, Value::List(xs));
    Ok(Value::Nil)
}

// Lists.

fn index_of(_: &mut Ctx, args: Vec<Value>) -> Result {
    let found = list_ref(&args[0]).iter().position(|x| x.equals(&args[1]));
    Ok(found.map_or(Value::Nil, |i| Value::Int(i as i64)))
}

fn count(_: &mut Ctx, args: Vec<Value>) -> Result {
    let n = list_ref(&args[0])
        .iter()
        .filter(|x| x.equals(&args[1]))
        .count();
    Ok(Value::Int(n as i64))
}

/// `slice(xs, start, end)`, as Python's `xs[start:end]`: a negative
/// position counts from the end, and positions past either end are cut.
fn slice(_: &mut Ctx, args: Vec<Value>) -> Result {
    let xs = list_ref(&args[0]);
    let len = xs.len() as i64;
    let at = |i: i64| if i < 0 { (len + i).max(0) } else { i.min(len) } as usize;
    let (from, to) = (at(int(&args[1])), at(int(&args[2])));
    let part = if from < to {
        xs[from..to].to_vec()
    } else {
        Vec::new()
    };
    Ok(Value::List(Arc::new(part)))
}

fn sum(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    let xs = list_ref(&args[0]);
    if ctx.ret_type() == Some(&Type::Float) {
        let total = xs
            .iter()
            .map(|x| match x {
                Value::Float(f) => *f,
                Value::Int(n) => *n as f64,
                other => unreachable!("sum of a {}", other.type_name()),
            })
            .fold(0.0, |a, b| a + b);
        return Ok(Value::Float(total));
    }
    let mut total: i64 = 0;
    for x in xs {
        total = total.wrapping_add(int(x));
    }
    Ok(Value::Int(total))
}

fn min(_: &mut Ctx, args: Vec<Value>) -> Result {
    list_ref(&args[0])
        .iter()
        .min_by(|a, b| order(a, b))
        .cloned()
        .ok_or_else(|| error("min of an empty list"))
}

fn max(_: &mut Ctx, args: Vec<Value>) -> Result {
    // `max_by` keeps the last of equal elements; take the first, as Python.
    list_ref(&args[0])
        .iter()
        .rev()
        .max_by(|a, b| order(a, b))
        .cloned()
        .ok_or_else(|| error("max of an empty list"))
}

/// `range(start, end)`: `start` up to, not including, `end`.
fn range(_: &mut Ctx, args: Vec<Value>) -> Result {
    let (start, end) = (int(&args[0]), int(&args[1]));
    if end.saturating_sub(start) > 100_000_000 {
        return Err(error(format!(
            "range({start}, {end}) would hold over 100 million ints"
        )));
    }
    Ok(Value::List(Arc::new(
        (start..end).map(Value::Int).collect(),
    )))
}

// Dicts.

fn get(_: &mut Ctx, args: Vec<Value>) -> Result {
    let mut args = args.into_iter();
    let d = args.next().expect("three arguments");
    let key = Key(args.next().expect("three arguments"));
    let default = args.next().expect("three arguments");
    Ok(dict(&d).get(&key).cloned().unwrap_or(default))
}

fn keys(_: &mut Ctx, args: Vec<Value>) -> Result {
    Ok(Value::List(Arc::new(
        dict(&args[0]).keys().map(|k| k.0.clone()).collect(),
    )))
}

fn values(_: &mut Ctx, args: Vec<Value>) -> Result {
    Ok(Value::List(Arc::new(
        dict(&args[0]).values().cloned().collect(),
    )))
}

fn items(_: &mut Ctx, args: Vec<Value>) -> Result {
    let pairs = dict(&args[0])
        .iter()
        .map(|(k, v)| Value::Tuple(vec![k.0.clone(), v.clone()]))
        .collect();
    Ok(Value::List(Arc::new(pairs)))
}

// Sets.

fn set_union(_: &mut Ctx, args: Vec<Value>) -> Result {
    let mut args = args.into_iter();
    let (mut a, b) = (
        set(args.next().expect("two")),
        set(args.next().expect("two")),
    );
    Arc::make_mut(&mut a).extend(b.iter().cloned());
    Ok(Value::Set(a))
}

fn set_inter(_: &mut Ctx, args: Vec<Value>) -> Result {
    let mut args = args.into_iter();
    let (a, b) = (
        set(args.next().expect("two")),
        set(args.next().expect("two")),
    );
    Ok(Value::Set(Arc::new(a.intersection(&b).cloned().collect())))
}

fn set_diff(_: &mut Ctx, args: Vec<Value>) -> Result {
    let mut args = args.into_iter();
    let (a, b) = (
        set(args.next().expect("two")),
        set(args.next().expect("two")),
    );
    Ok(Value::Set(Arc::new(a.difference(&b).cloned().collect())))
}

// Checks on the element type.

/// Whether values of `ty` have an order that means something to people:
/// numbers, chars, strings, bools, and tuples of those.
fn ordered(ty: &Type) -> bool {
    match ty {
        Type::Int | Type::Float | Type::Char | Type::Str | Type::Bool => true,
        Type::Tuple(items) => items.iter().all(ordered),
        _ => false,
    }
}

fn element(args: &[ArgInfo]) -> Option<&Type> {
    match args.first().map(|a| &a.ty) {
        Some(Type::List(t)) => Some(t),
        _ => None,
    }
}

fn check_ordered(name: &str, args: &[ArgInfo]) -> std::result::Result<(), String> {
    match element(args) {
        Some(t) if !ordered(t) => Err(format!(
            "`{name}` needs a list of numbers, chars, strings, bools or tuples of those, found a `list {t}`"
        )),
        _ => Ok(()),
    }
}

fn sort_check(args: &[ArgInfo]) -> std::result::Result<(), String> {
    check_ordered("sort", args)
}

fn min_check(args: &[ArgInfo]) -> std::result::Result<(), String> {
    check_ordered("min", args)
}

fn max_check(args: &[ArgInfo]) -> std::result::Result<(), String> {
    check_ordered("max", args)
}

fn sum_check(args: &[ArgInfo]) -> std::result::Result<(), String> {
    match element(args) {
        Some(Type::Int | Type::Float) | None => Ok(()),
        Some(t) => Err(format!(
            "`sum` needs a list of ints or floats, found a `list {t}`"
        )),
    }
}

// Functions that take a function value.

fn bool_of(v: Value) -> bool {
    match v {
        Value::Bool(b) => b,
        other => unreachable!("expected a bool, got a {}", other.type_name()),
    }
}

fn map(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    let mut out = Vec::with_capacity(list_ref(&args[0]).len());
    for x in list_ref(&args[0]) {
        out.push(ctx.call(&args[1], vec![x.clone()])?);
    }
    Ok(Value::List(Arc::new(out)))
}

fn filter(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    let mut out = Vec::new();
    for x in list_ref(&args[0]) {
        if bool_of(ctx.call(&args[1], vec![x.clone()])?) {
            out.push(x.clone());
        }
    }
    Ok(Value::List(Arc::new(out)))
}

fn reduce(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    let mut acc = args[1].clone();
    for x in list_ref(&args[0]) {
        acc = ctx.call(&args[2], vec![acc, x.clone()])?;
    }
    Ok(acc)
}

fn any(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    for x in list_ref(&args[0]) {
        if bool_of(ctx.call(&args[1], vec![x.clone()])?) {
            return Ok(Value::Bool(true));
        }
    }
    Ok(Value::Bool(false))
}

fn all(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    for x in list_ref(&args[0]) {
        if !bool_of(ctx.call(&args[1], vec![x.clone()])?) {
            return Ok(Value::Bool(false));
        }
    }
    Ok(Value::Bool(true))
}

/// A stable merge sort that asks the program's `less` function, which may
/// throw: Rust's own sort cannot stop part way.
fn merge_sort(
    ctx: &mut Ctx,
    less: &Value,
    xs: Vec<Value>,
) -> std::result::Result<Vec<Value>, NativeError> {
    if xs.len() <= 1 {
        return Ok(xs);
    }
    let mut left = xs;
    let right = left.split_off(left.len() / 2);
    let left = merge_sort(ctx, less, left)?;
    let right = merge_sort(ctx, less, right)?;
    let mut out = Vec::with_capacity(left.len() + right.len());
    let (mut l, mut r) = (left.into_iter().peekable(), right.into_iter().peekable());
    while let (Some(a), Some(b)) = (l.peek(), r.peek()) {
        // Take from the right only when it is strictly less: stable.
        if bool_of(ctx.call(less, vec![b.clone(), a.clone()])?) {
            out.push(r.next().expect("peeked"));
        } else {
            out.push(l.next().expect("peeked"));
        }
    }
    out.extend(l);
    out.extend(r);
    Ok(out)
}

fn sort_by(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    let mut args = args.into_iter();
    let xs = list(args.next().expect("two arguments"));
    let less = args.next().expect("two arguments");
    match merge_sort(ctx, &less, xs.to_vec()) {
        Ok(sorted) => {
            ctx.store(0, Value::List(Arc::new(sorted)));
            Ok(Value::Nil)
        }
        Err(e) => {
            // The list was moved out of its variable: put it back as it was.
            ctx.store(0, Value::List(xs));
            Err(e)
        }
    }
}

pub fn add(lib: &mut Library) {
    lib.func("insert(xs &list T, i int, x T)", insert)
        .func("pop(xs &list T) T", pop)
        .func_checked("sort(xs &list T)", sort, Some(sort_check))
        .func("reverse(xs &list T)", reverse)
        .func("index_of(xs list T, x T) int?", index_of)
        .func("count(xs list T, x T) int", count)
        .func("get(d dict K V, key K, default V) V", get)
        .func("slice(xs list T, start int, end int) list T", slice)
        .func("keys(d dict K V) list K", keys)
        .func("values(d dict K V) list V", values)
        .func("items(d dict K V) list (K, V)", items)
        .func_checked("sum(xs list T) T", sum, Some(sum_check))
        .func_checked("min(xs list T) T", min, Some(min_check))
        .func_checked("max(xs list T) T", max, Some(max_check))
        .func("range(start int, end int) list int", range)
        .func("set_union(a set T, b set T) set T", set_union)
        .func("set_inter(a set T, b set T) set T", set_inter)
        .func("set_diff(a set T, b set T) set T", set_diff)
        .func("map(xs list T, f func(T) U) list U", map)
        .func("filter(xs list T, keep func(T) bool) list T", filter)
        .func("reduce(xs list T, init U, f func(U, T) U) U", reduce)
        .func("sort_by(xs &list T, less func(T, T) bool)", sort_by)
        .func("any(xs list T, test func(T) bool) bool", any)
        .func("all(xs list T, test func(T) bool) bool", all);
}
