//! Runtime values. Everything is a value: assigning, passing to a
//! function, starting a spin or sending on a channel copies it. Only a
//! channel is a handle: copies refer to the same channel.

use std::fmt;
use std::sync::Arc;

/// The names of a struct and its fields, shared by all its values.
#[derive(Debug, PartialEq, Eq)]
pub struct StructInfo {
    pub name: String,
    pub fields: Vec<String>,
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
            (Value::Tuple(x), Value::Tuple(y)) => {
                x.len() == y.len() && x.iter().zip(y).all(|(p, q)| p.equals(q))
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
            Value::Nil => f.write_str("nil"),
            Value::Caught(_) => f.write_str("<caught exception>"),
            Value::Tuple(values) => {
                f.write_str("(")?;
                for (i, value) in values.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{value:?}")?;
                }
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
