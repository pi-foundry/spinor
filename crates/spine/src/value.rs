//! Runtime values. Everything is a value: assigning, passing to a
//! function, starting a spin or sending on a channel copies it. Only a
//! channel and a stdlib [`Handle`] (an open `File`) are shared: copies
//! refer to the same channel or file.

use std::any::Any;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;

/// The names of a struct and its fields, shared by all its values.
#[derive(Debug, PartialEq, Eq)]
pub struct StructInfo {
    pub name: String,
    pub fields: Vec<String>,
}

/// A stdlib object that a program holds but cannot look inside, such as
/// an open `File`. Its type is the name a library declared with
/// [`crate::native::Library::handle`]. Copies refer to the same object.
#[derive(Clone)]
pub struct Handle {
    pub kind: Arc<str>,
    pub inner: Arc<dyn Any + Send + Sync>,
}

impl Handle {
    pub fn new(kind: &str, inner: impl Any + Send + Sync) -> Handle {
        Handle {
            kind: kind.into(),
            inner: Arc::new(inner),
        }
    }

    /// The object inside, if it is a `T`.
    pub fn get<T: Any>(&self) -> Option<&T> {
        self.inner.downcast_ref()
    }
}

/// A function value: a named function, or a `func` literal with the
/// values it copied when it was made.
#[derive(Debug)]
pub enum Func {
    Named(String),
    Closure {
        params: Vec<String>,
        body: Arc<Vec<crate::ast::Stmt>>,
        captured: Vec<(String, Value)>,
    },
}

#[derive(Clone)]
pub enum Value {
    Int(i64),
    Float(f64),
    Char(char),
    Bool(bool),
    Str(Arc<str>),
    Chan(spinor::Chan<Value>),
    Struct(Arc<StructInfo>, Vec<Value>),
    Tuple(Vec<Value>),
    /// Collections share their storage until one copy changes
    /// (copy-on-write through `Arc::make_mut`), so copying them is cheap.
    List(Arc<Vec<Value>>),
    Dict(Arc<BTreeMap<Key, Value>>),
    Set(Arc<BTreeSet<Key>>),
    Handle(Handle),
    /// A function value. Copies share it; nothing inside it changes.
    Func(Arc<Func>),
    Nil,
    /// The value being handled by a `catch`, kept so `throw;` can throw it
    /// again. Never visible to a program.
    Caught(Arc<crate::interp::RuntimeError>),
}

impl Value {
    pub fn type_name(&self) -> String {
        match self {
            Value::Int(_) => "int".into(),
            Value::Float(_) => "float".into(),
            Value::Char(_) => "char".into(),
            Value::Bool(_) => "bool".into(),
            Value::Str(_) => "string".into(),
            Value::Chan(_) => "chan".into(),
            Value::Struct(info, _) => info.name.clone(),
            Value::Tuple(_) => "tuple".into(),
            Value::List(_) => "list".into(),
            Value::Dict(_) => "dict".into(),
            Value::Set(_) => "set".into(),
            Value::Handle(h) => h.kind.to_string(),
            Value::Func(_) => "func".into(),
            Value::Nil => "nil".into(),
            Value::Caught(_) => "caught exception".into(),
        }
    }

    /// `==`. The checker makes sure both sides have the same type.
    pub fn equals(&self, other: &Value) -> bool {
        match (self, other) {
            (Value::Int(a), Value::Int(b)) => a == b,
            (Value::Float(a), Value::Float(b)) => a == b,
            (Value::Char(a), Value::Char(b)) => a == b,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Str(a), Value::Str(b)) => a == b,
            (Value::Chan(a), Value::Chan(b)) => a.same_channel(b),
            (Value::Struct(a, x), Value::Struct(b, y)) => {
                a == b && x.len() == y.len() && x.iter().zip(y).all(|(p, q)| p.equals(q))
            }
            (Value::Nil, Value::Nil) => true,
            (Value::Handle(a), Value::Handle(b)) => Arc::ptr_eq(&a.inner, &b.inner),
            (Value::Tuple(x), Value::Tuple(y)) => all_equal(x, y),
            (Value::List(x), Value::List(y)) => all_equal(x, y),
            (Value::Set(x), Value::Set(y)) => x == y,
            (Value::Dict(x), Value::Dict(y)) => {
                x.len() == y.len()
                    && x.iter()
                        .zip(y.iter())
                        .all(|((k1, v1), (k2, v2))| k1 == k2 && v1.equals(v2))
            }
            _ => false,
        }
    }

    /// A struct field by name, or a tuple part by number (`"0"`, `"1"`).
    pub fn field(&self, name: &str) -> Option<&Value> {
        match self {
            Value::Struct(info, values) => info
                .fields
                .iter()
                .position(|f| f == name)
                .map(|i| &values[i]),
            Value::Tuple(values) => name.parse::<usize>().ok().and_then(|i| values.get(i)),
            _ => None,
        }
    }

    pub fn field_mut(&mut self, name: &str) -> Option<&mut Value> {
        match self {
            Value::Struct(info, values) => info
                .fields
                .iter()
                .position(|f| f == name)
                .map(|i| &mut values[i]),
            Value::Tuple(values) => name.parse::<usize>().ok().and_then(|i| values.get_mut(i)),
            _ => None,
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Int(n) => write!(f, "{n}"),
            // `2.0`, `0.1`, `1e300`, `inf`, `NaN`: always visibly a float.
            Value::Float(x) => write!(f, "{x:?}"),
            Value::Char(c) => write!(f, "{c}"),
            Value::Bool(b) => write!(f, "{b}"),
            Value::Str(s) => f.write_str(s),
            Value::Chan(c) => write!(f, "chan({})", c.cap()),
            Value::Struct(info, values) => {
                write!(f, "{}{{", info.name)?;
                for (i, (name, value)) in info.fields.iter().zip(values).enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{name}: {value:?}")?;
                }
                f.write_str("}")
            }
            Value::List(items) => {
                f.write_str("[")?;
                write_items(f, items.iter())?;
                f.write_str("]")
            }
            Value::Set(items) => {
                f.write_str("{")?;
                write_items(f, items.iter().map(|k| &k.0))?;
                f.write_str("}")
            }
            Value::Dict(entries) => {
                f.write_str("{")?;
                for (i, (k, v)) in entries.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{:?}: {v:?}", k.0)?;
                }
                f.write_str("}")
            }
            Value::Nil => f.write_str("nil"),
            Value::Handle(h) => write!(f, "<{}>", h.kind),
            Value::Func(func) => match &**func {
                Func::Named(name) => write!(f, "<func {name}>"),
                Func::Closure { .. } => f.write_str("<func>"),
            },
            Value::Caught(_) => f.write_str("<caught exception>"),
            Value::Tuple(values) => {
                f.write_str("(")?;
                write_items(f, values.iter())?;
                f.write_str(")")
            }
        }
    }
}

impl fmt::Debug for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Str(s) => write!(f, "{s:?}"),
            Value::Char(c) => write!(f, "{c:?}"),
            other => write!(f, "{other}"),
        }
    }
}

/// `a, b, c`, with strings and chars quoted.
fn write_items<'a>(
    f: &mut fmt::Formatter<'_>,
    items: impl Iterator<Item = &'a Value>,
) -> fmt::Result {
    for (i, value) in items.enumerate() {
        if i > 0 {
            f.write_str(", ")?;
        }
        write!(f, "{value:?}")?;
    }
    Ok(())
}

fn all_equal(x: &[Value], y: &[Value]) -> bool {
    x.len() == y.len() && x.iter().zip(y).all(|(p, q)| p.equals(q))
}

/// A dict key or set element. The checker allows only ints, chars, bools,
/// strings, and tuples and structs of those, which all have an order.
#[derive(Clone)]
pub struct Key(pub Value);

/// The order of keys: by value within a type, part by part for tuples and
/// structs.
fn order(a: &Value, b: &Value) -> Ordering {
    fn rank(v: &Value) -> u8 {
        match v {
            Value::Int(_) => 0,
            Value::Char(_) => 1,
            Value::Bool(_) => 2,
            Value::Str(_) => 3,
            Value::Tuple(_) => 4,
            Value::Struct(..) => 5,
            _ => 6,
        }
    }
    match (a, b) {
        (Value::Int(x), Value::Int(y)) => x.cmp(y),
        (Value::Char(x), Value::Char(y)) => x.cmp(y),
        (Value::Bool(x), Value::Bool(y)) => x.cmp(y),
        (Value::Str(x), Value::Str(y)) => x.cmp(y),
        (Value::Tuple(x), Value::Tuple(y)) | (Value::Struct(_, x), Value::Struct(_, y)) => x
            .iter()
            .zip(y)
            .map(|(p, q)| order(p, q))
            .find(|o| o.is_ne())
            .unwrap_or_else(|| x.len().cmp(&y.len())),
        _ => rank(a).cmp(&rank(b)),
    }
}

impl Ord for Key {
    fn cmp(&self, other: &Key) -> Ordering {
        order(&self.0, &other.0)
    }
}

impl PartialOrd for Key {
    fn partial_cmp(&self, other: &Key) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Key {
    fn eq(&self, other: &Key) -> bool {
        self.cmp(other).is_eq()
    }
}

impl Eq for Key {}
