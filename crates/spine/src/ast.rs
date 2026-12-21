//! The syntax tree.

use std::fmt;
use std::sync::Arc;

use crate::lexer::Pos;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Program {
    pub structs: Vec<StructDef>,
    pub functions: Vec<Function>,
    /// Top-level constants (`int MAX = 100;`), in the order written.
    pub globals: Vec<Global>,
}

/// A top-level constant: `float RATE = 0.5;`. Its value is worked out once,
/// before `main` runs, and never changes.
#[derive(Debug, Clone, PartialEq)]
pub struct Global {
    pub ty: Type,
    pub name: String,
    pub value: Expr,
    pub pos: Pos,
}

/// Whether `name` is written as a constant: two or more characters, a
/// capital letter first and no lowercase letters (`MAX`, `M_PI`, `EOF`).
/// A struct name has a lowercase letter (`Point`, `NotFound`), or is a
/// single capital letter.
pub fn is_constant_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(char::is_uppercase)
        && name.chars().count() >= 2
        && !name.chars().any(char::is_lowercase)
}

/// `int`, `float`, `char`, `bool`, `string`, `chan T`, or a struct name.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Type {
    Int,
    Float,
    Char,
    Bool,
    Str,
    Chan(Box<Type>),
    Struct(String),
    /// `(int, string)`: two or more values together.
    Tuple(Vec<Type>),
    /// `T?`: a `T`, or `nil`.
    Optional(Box<Type>),
    /// The type of `nil`, whose only value is `nil`.
    Nil,
    /// `list T`: a growable list, indexed from 0.
    List(Box<Type>),
    /// `dict K V`: keys to values. Keys come out in sorted order.
    Dict(Box<Type>, Box<Type>),
    /// `set T`: values without repeats, in sorted order.
    Set(Box<Type>),
    /// A type variable in a stdlib signature, such as `T` in
    /// `sum(xs list T) T`. Never in a program.
    Var(String),
    /// Any value: only in a stdlib signature, as in `printf(f string,
    /// args ...any)`.
    Any,
    /// `func(int, string) bool`: a function value, made by a `func`
    /// literal or by naming a function. `None` returns nothing.
    Func(Vec<Type>, Option<Box<Type>>),
}

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Type::Int => f.write_str("int"),
            Type::Float => f.write_str("float"),
            Type::Char => f.write_str("char"),
            Type::Bool => f.write_str("bool"),
            Type::Str => f.write_str("string"),
            Type::Chan(elem) => write!(f, "chan {elem}"),
            Type::Struct(name) => f.write_str(name),
            Type::Optional(inner) => write!(f, "{inner}?"),
            Type::Nil => f.write_str("nil"),
            Type::List(elem) => write!(f, "list {elem}"),
            Type::Dict(key, value) => write!(f, "dict {key} {value}"),
            Type::Set(elem) => write!(f, "set {elem}"),
            Type::Var(name) => f.write_str(name),
            Type::Any => f.write_str("any"),
            Type::Func(params, ret) => {
                f.write_str("func(")?;
                for (i, t) in params.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{t}")?;
                }
                f.write_str(")")?;
                match ret {
                    Some(t) => write!(f, " {t}"),
                    None => Ok(()),
                }
            }
            Type::Tuple(items) => {
                f.write_str("(")?;
                for (i, t) in items.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{t}")?;
                }
                f.write_str(")")
            }
        }
    }
}

/// `struct Point { int x; int y; }`
#[derive(Debug, Clone, PartialEq)]
pub struct StructDef {
    pub name: String,
    pub fields: Vec<(String, Type)>,
    pub pos: Pos,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Param {
    pub name: String,
    pub ty: Type,
}

/// `func name(a int, b string) int { ... }`
#[derive(Debug, Clone, PartialEq)]
pub struct Function {
    pub name: String,
    pub params: Vec<Param>,
    /// `None` when the function returns nothing (it still needs `return;`).
    pub ret: Option<Type>,
    pub body: Vec<Stmt>,
    pub pos: Pos,
}

/// Something that can be assigned to: `x`, `p.x`, `line.start.x`, `t.0`,
/// `xs[i]`, `d[k].count`.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    pub name: String,
    pub path: Vec<Step>,
    pub pos: Pos,
}

/// One step into a value: a field (or tuple part), or an index.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    Field(String),
    Index(Expr),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Stmt {
    /// `int x = 1;` or `int x;` (zero value).
    Decl {
        ty: Type,
        name: String,
        value: Option<Expr>,
        pos: Pos,
    },
    /// `int q, int r = divmod(a, b);`: one variable per part of a tuple.
    DeclTuple {
        vars: Vec<(Type, String)>,
        value: Expr,
        pos: Pos,
    },
    Assign {
        target: Place,
        value: Expr,
        pos: Pos,
    },
    If {
        cond: Expr,
        then: Vec<Stmt>,
        otherwise: Option<Vec<Stmt>>,
    },
    While {
        cond: Expr,
        body: Vec<Stmt>,
    },
    /// `for (init; cond; step) { ... }`. Each part may be left out; no
    /// condition means "forever". A variable declared in `init` belongs to
    /// the loop.
    For {
        init: Option<Box<Stmt>>,
        cond: Option<Expr>,
        step: Option<Box<Stmt>>,
        body: Vec<Stmt>,
    },
    /// `for (int x in xs) { ... }`: over a list, a set, a dict's keys or
    /// a string's characters.
    ForIn {
        ty: Type,
        name: String,
        iter: Expr,
        body: Vec<Stmt>,
        pos: Pos,
    },
    Break {
        pos: Pos,
    },
    /// `throw value;`, or `throw;` inside a catch to throw the same value
    /// again. The checker fills in `ty`, the thrown value's type.
    Throw {
        value: Option<Expr>,
        ty: Option<Type>,
        pos: Pos,
    },
    /// `try { ... } catch (T e) { ... } catch (...) { ... }`
    Try {
        body: Vec<Stmt>,
        catches: Vec<Catch>,
        pos: Pos,
    },
    Continue {
        pos: Pos,
    },
    Return {
        value: Option<Expr>,
        pos: Pos,
    },
    /// `spin f(args);`
    Spin {
        call: Call,
    },
    Yield {
        pos: Pos,
    },
    /// `c <- value;`
    Send {
        chan: Expr,
        value: Expr,
        pos: Pos,
    },
    Expr(Expr),
    Block(Vec<Stmt>),
}

/// One `catch` of a `try`. `ty` is `None` for `catch (...)`.
#[derive(Debug, Clone, PartialEq)]
pub struct Catch {
    pub ty: Option<Type>,
    pub name: Option<String>,
    pub body: Vec<Stmt>,
    pub pos: Pos,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Call {
    pub name: String,
    pub args: Vec<Expr>,
    pub pos: Pos,
    /// For a stdlib function, the result type the checker worked out
    /// (`sum` of a `list float` gives `float`).
    pub ret: Option<Type>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    Neg,
    Not,
    /// `~`, bitwise not.
    BitNot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
    BitAnd,
    BitOr,
    BitXor,
    Shl,
    Shr,
}

impl fmt::Display for BinaryOp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            BinaryOp::Add => "+",
            BinaryOp::Sub => "-",
            BinaryOp::Mul => "*",
            BinaryOp::Div => "/",
            BinaryOp::Rem => "%",
            BinaryOp::Eq => "==",
            BinaryOp::Ne => "!=",
            BinaryOp::Lt => "<",
            BinaryOp::Le => "<=",
            BinaryOp::Gt => ">",
            BinaryOp::Ge => ">=",
            BinaryOp::And => "&&",
            BinaryOp::Or => "||",
            BinaryOp::BitAnd => "&",
            BinaryOp::BitOr => "|",
            BinaryOp::BitXor => "^",
            BinaryOp::Shl => "<<",
            BinaryOp::Shr => ">>",
        };
        f.write_str(s)
    }
}

/// A piece of a `$"..."` string.
#[derive(Debug, Clone, PartialEq)]
pub enum InterpExpr {
    Text(String),
    Hole {
        expr: Expr,
        /// Right-aligned to this many characters; negative: left-aligned.
        width: Option<i64>,
        /// The C# format as written (`F2`), and the printf format it
        /// became (`%.2f`), which includes the width.
        format: Option<(String, String)>,
    },
}

/// `func (x int) int { return x * k; }`: a function literal. It copies
/// the variables it uses from the code around it when it is made
/// (`captures`, filled in by the checker) and can only read them.
#[derive(Debug, Clone, PartialEq)]
pub struct Lambda {
    pub params: Vec<Param>,
    pub ret: Option<Type>,
    /// Shared with every function value made from this literal.
    pub body: Arc<Vec<Stmt>>,
    pub captures: Vec<String>,
    pub pos: Pos,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Int(i64, Pos),
    Float(f64, Pos),
    Char(char, Pos),
    Str(Arc<str>, Pos),
    /// `$"Hi {name}"`: text and holes, joined into a string.
    Interp(Vec<InterpExpr>, Pos),
    Bool(bool, Pos),
    Nil(Pos),
    Var {
        name: String,
        pos: Pos,
    },
    Call(Call),
    /// `p.x`
    Field {
        expr: Box<Expr>,
        field: String,
        pos: Pos,
    },
    /// `Point{x: 1, y: 2}`; missing fields get their zero value.
    StructLit {
        name: String,
        fields: Vec<(String, Expr)>,
        pos: Pos,
    },
    Unary {
        op: UnaryOp,
        expr: Box<Expr>,
        pos: Pos,
    },
    /// `<-c`. The checker fills in `elem`, the channel's element type, so a
    /// receive on a closed channel can return that type's zero value.
    Recv {
        chan: Box<Expr>,
        elem: Option<Type>,
        pos: Pos,
    },
    Binary {
        op: BinaryOp,
        left: Box<Expr>,
        right: Box<Expr>,
        pos: Pos,
    },
    /// `(1, "one")`
    Tuple {
        items: Vec<Expr>,
        pos: Pos,
    },
    /// `[1, 2, 3]`. The checker fills in the element type.
    List {
        items: Vec<Expr>,
        pos: Pos,
    },
    /// `{"a", "b"}`, or `{}` where a set is wanted.
    Set {
        items: Vec<Expr>,
        pos: Pos,
    },
    /// `{"a": 1, "b": 2}`. The parser reads `{}` as an empty dict; where a
    /// set is wanted, the checker turns it into an empty set.
    Dict {
        entries: Vec<(Expr, Expr)>,
        pos: Pos,
    },
    /// `xs[i]`, `d[k]`, `s[i]`. The checker fills in `zero`, the value a
    /// dict gives for a missing key.
    Index {
        expr: Box<Expr>,
        index: Box<Expr>,
        zero: Option<Type>,
        pos: Pos,
    },
    /// `&x` as a call argument, for a stdlib function that stores into `x`
    /// (`scanf`). The checker removes it, leaving `x`.
    AddrOf {
        expr: Box<Expr>,
        pos: Pos,
    },
    /// `(float) n`. The checker also adds casts where C converts on its
    /// own: an int used as a float, a char used as an int.
    Cast {
        to: Type,
        expr: Box<Expr>,
        pos: Pos,
    },
    /// A function literal.
    Lambda(Box<Lambda>),
    /// A call of a function value: `f(x)` where `f` is a variable,
    /// `handlers[i](x)`, `make_adder(2)(3)`.
    Apply {
        callee: Box<Expr>,
        args: Vec<Expr>,
        pos: Pos,
    },
}

impl Expr {
    pub fn pos(&self) -> Pos {
        match self {
            Expr::Var { pos, .. }
            | Expr::Field { pos, .. }
            | Expr::StructLit { pos, .. }
            | Expr::Unary { pos, .. }
            | Expr::Recv { pos, .. }
            | Expr::Binary { pos, .. }
            | Expr::Cast { pos, .. }
            | Expr::Tuple { pos, .. }
            | Expr::List { pos, .. }
            | Expr::Set { pos, .. }
            | Expr::Dict { pos, .. }
            | Expr::Index { pos, .. }
            | Expr::AddrOf { pos, .. }
            | Expr::Apply { pos, .. } => *pos,
            Expr::Lambda(l) => l.pos,
            Expr::Call(call) => call.pos,
            Expr::Int(_, pos)
            | Expr::Float(_, pos)
            | Expr::Char(_, pos)
            | Expr::Str(_, pos)
            | Expr::Interp(_, pos)
            | Expr::Bool(_, pos)
            | Expr::Nil(pos) => *pos,
        }
    }
}

/// `v`, `v.f.g` or `xs[i].f` as an assignment target, if the expression is
/// one.
pub fn as_place(expr: &Expr) -> Option<Place> {
    match expr {
        Expr::Var { name, pos } => Some(Place {
            name: name.clone(),
            path: Vec::new(),
            pos: *pos,
        }),
        Expr::Field { expr, field, .. } => {
            let mut place = as_place(expr)?;
            place.path.push(Step::Field(field.clone()));
            Some(place)
        }
        Expr::Index { expr, index, .. } => {
            let mut place = as_place(expr)?;
            place.path.push(Step::Index((**index).clone()));
            Some(place)
        }
        _ => None,
    }
}
