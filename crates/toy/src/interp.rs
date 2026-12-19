//! A tree-walking interpreter. Each spin evaluates the tree on its own
//! stack, so `yield`, `sleep` and channel operations simply call spinor
//! and the whole Rust call chain of that spin pauses.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::io::Write;
use std::panic::{self, AssertUnwindSafe};
use std::rc::Rc;
use std::time::Duration;

use crate::ast::*;
use crate::lexer::Pos;
use crate::value::Value;

/// An error while running. It stops the whole program, like a Go panic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeError {
    pub msg: String,
    pub pos: Pos,
}

impl fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.pos, self.msg)
    }
}

fn err<T>(pos: Pos, msg: impl Into<String>) -> Result<T, RuntimeError> {
    Err(RuntimeError {
        msg: msg.into(),
        pos,
    })
}

/// Why a program stopped early.
#[derive(Debug)]
pub enum RunError {
    Runtime(RuntimeError),
    /// Every remaining spin is blocked.
    Deadlock {
        blocked: usize,
    },
    Spinor(spinor::RunError),
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RunError::Runtime(e) => write!(f, "runtime error at {e}"),
            RunError::Deadlock { blocked } => {
                write!(f, "all spins are asleep - deadlock! ({blocked} blocked)")
            }
            RunError::Spinor(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for RunError {}

/// Settings for one run.
#[derive(Debug, Clone)]
pub struct Options {
    /// Bytes of stack per spin (default 8 MiB, like a C thread; the OS backs
    /// only the pages a spin touches).
    pub stack_size: usize,
    /// Stack bytes kept free: a call that would leave less than this fails
    /// with a clean "stack overflow" error instead of hitting the guard page.
    pub stack_reserve: usize,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            stack_size: 8 * 1024 * 1024,
            stack_reserve: 64 * 1024,
        }
    }
}

pub type Output = Rc<RefCell<dyn Write>>;

struct Inner {
    functions: Vec<Function>,
    index: HashMap<String, usize>,
    out: Output,
    stack_reserve: usize,
}

/// Cheap to clone: every spin holds one.
#[derive(Clone)]
struct Interp(Rc<Inner>);

enum Flow {
    Normal,
    Return(Value),
}

type Scope = HashMap<String, Value>;

/// Run a checked program. `main` and every spin must finish.
pub fn run(program: &Program, out: Output, options: &Options) -> Result<(), RunError> {
    let index = program
        .functions
        .iter()
        .enumerate()
        .map(|(i, f)| (f.name.clone(), i))
        .collect();
    let inner = Inner {
        functions: program.functions.clone(),
        index,
        out,
        stack_reserve: options.stack_reserve,
    };
    let interp = Interp(Rc::new(inner));
    let config = spinor::Config::default().stack_size(options.stack_size);
    let main_pos = program
        .functions
        .iter()
        .find(|f| f.name == "main")
        .map(|f| f.pos)
        .unwrap_or_default();

    // A runtime error in any spin is raised as a panic carrying the error.
    // `resume_unwind` skips the panic hook, so nothing extra is printed.
    let result = panic::catch_unwind(AssertUnwindSafe(|| {
        spinor::run_with(config, move || {
            interp.spin_body("main", Vec::new(), main_pos)
        })
    }));
    match result {
        Ok(Ok(())) => Ok(()),
        Ok(Err(spinor::RunError::Deadlock { blocked })) => Err(RunError::Deadlock { blocked }),
        Ok(Err(other)) => Err(RunError::Spinor(other)),
        Err(payload) => match payload.downcast::<RuntimeError>() {
            Ok(error) => Err(RunError::Runtime(*error)),
            Err(payload) => panic::resume_unwind(payload),
        },
    }
}

impl Interp {
    /// The body of a spin: call the function, and turn an error into a panic
    /// that ends the run.
    fn spin_body(&self, name: &str, args: Vec<Value>, pos: Pos) {
        if let Err(error) = self.call(name, args, pos, 0) {
            panic::resume_unwind(Box::new(error));
        }
    }

    fn call(
        &self,
        name: &str,
        args: Vec<Value>,
        pos: Pos,
        depth: usize,
    ) -> Result<Value, RuntimeError> {
        spinor::maybe_yield();
        if let Some(&i) = self.0.index.get(name) {
            // Like Go's stack check in every function prologue, but we
            // cannot grow the stack, so we stop with an error instead.
            if spinor::stack_remaining().is_some_and(|left| left < self.0.stack_reserve) {
                return err(pos, format!("stack overflow after {depth} nested calls"));
            }
            let f = &self.0.functions[i];
            let scope: Scope = f.params.iter().cloned().zip(args).collect();
            let mut scopes = vec![scope];
            return match self.block(&f.body, &mut scopes, depth + 1)? {
                Flow::Return(v) => Ok(v),
                Flow::Normal => Ok(Value::Nil),
            };
        }
        self.builtin(name, args, pos)
    }

    fn builtin(&self, name: &str, args: Vec<Value>, pos: Pos) -> Result<Value, RuntimeError> {
        match (name, args.as_slice()) {
            ("print", _) => {
                let line = args
                    .iter()
                    .map(|v| v.to_string())
                    .collect::<Vec<_>>()
                    .join(" ");
                let mut out = self.0.out.borrow_mut();
                if writeln!(out, "{line}").and_then(|_| out.flush()).is_err() {
                    return err(pos, "cannot write output");
                }
                Ok(Value::Nil)
            }
            ("sleep", [Value::Int(ms)]) if *ms >= 0 => {
                spinor::sleep(Duration::from_millis(*ms as u64));
                Ok(Value::Nil)
            }
            ("sleep", [other]) => err(pos, format!("sleep needs milliseconds >= 0, got {other:?}")),
            ("chan", [Value::Int(cap)]) if *cap >= 0 => {
                Ok(Value::Chan(spinor::Chan::new(*cap as usize)))
            }
            ("chan", [other]) => err(pos, format!("chan needs a size >= 0, got {other:?}")),
            ("close", [Value::Chan(c)]) => match c.close() {
                Ok(()) => Ok(Value::Nil),
                Err(e) => err(pos, e.to_string()),
            },
            ("close", [other]) => err(
                pos,
                format!("close needs a channel, got {}", other.type_name()),
            ),
            ("len", [Value::Str(s)]) => Ok(Value::Int(s.chars().count() as i64)),
            ("len", [Value::Chan(c)]) => Ok(Value::Int(c.len() as i64)),
            ("len", [other]) => err(
                pos,
                format!("len needs a string or channel, got {}", other.type_name()),
            ),
            _ => err(pos, format!("unknown function `{name}`")),
        }
    }

    fn block(
        &self,
        stmts: &[Stmt],
        scopes: &mut Vec<Scope>,
        depth: usize,
    ) -> Result<Flow, RuntimeError> {
        scopes.push(Scope::new());
        let result = self.stmts(stmts, scopes, depth);
        scopes.pop();
        result
    }

    fn stmts(
        &self,
        stmts: &[Stmt],
        scopes: &mut Vec<Scope>,
        depth: usize,
    ) -> Result<Flow, RuntimeError> {
        for stmt in stmts {
            if let Flow::Return(v) = self.stmt(stmt, scopes, depth)? {
                return Ok(Flow::Return(v));
            }
        }
        Ok(Flow::Normal)
    }

    fn stmt(
        &self,
        stmt: &Stmt,
        scopes: &mut Vec<Scope>,
        depth: usize,
    ) -> Result<Flow, RuntimeError> {
        match stmt {
            Stmt::Let { name, value, .. } => {
                let value = self.expr(value, scopes, depth)?;
                if let Some(scope) = scopes.last_mut() {
                    scope.insert(name.clone(), value);
                }
            }
            Stmt::Assign { name, value, pos } => {
                let value = self.expr(value, scopes, depth)?;
                match scopes.iter_mut().rev().find_map(|s| s.get_mut(name)) {
                    Some(slot) => *slot = value,
                    None => return err(*pos, format!("assignment to undefined variable `{name}`")),
                }
            }
            Stmt::If {
                cond,
                then,
                otherwise,
            } => {
                if self.condition(cond, scopes, depth)? {
                    return self.block(then, scopes, depth);
                } else if let Some(otherwise) = otherwise {
                    return self.block(otherwise, scopes, depth);
                }
            }
            Stmt::While { cond, body } => {
                while self.condition(cond, scopes, depth)? {
                    if let Flow::Return(v) = self.block(body, scopes, depth)? {
                        return Ok(Flow::Return(v));
                    }
                    // A safe point: a busy loop cannot freeze other spins.
                    spinor::maybe_yield();
                }
            }
            Stmt::Return { value, .. } => {
                let value = match value {
                    Some(e) => self.expr(e, scopes, depth)?,
                    None => Value::Nil,
                };
                return Ok(Flow::Return(value));
            }
            Stmt::Spin { call } => {
                // Like Go's `go`, the arguments are evaluated by the parent.
                let args = self.args(&call.args, scopes, depth)?;
                let (me, name, pos) = (self.clone(), call.name.clone(), call.pos);
                spinor::spin(move || me.spin_body(&name, args, pos));
            }
            Stmt::Yield { .. } => spinor::yield_now(),
            Stmt::Send { chan, value, pos } => {
                let chan = self.expr(chan, scopes, depth)?;
                let value = self.expr(value, scopes, depth)?;
                match chan {
                    Value::Chan(c) => {
                        if c.send(value).is_err() {
                            return err(*pos, "send on closed channel");
                        }
                    }
                    other => return err(*pos, format!("cannot send to a {}", other.type_name())),
                }
            }
            Stmt::Expr(expr) => {
                self.expr(expr, scopes, depth)?;
            }
            Stmt::Block(stmts) => return self.block(stmts, scopes, depth),
        }
        Ok(Flow::Normal)
    }

    fn condition(
        &self,
        expr: &Expr,
        scopes: &mut Vec<Scope>,
        depth: usize,
    ) -> Result<bool, RuntimeError> {
        match self.expr(expr, scopes, depth)? {
            Value::Bool(b) => Ok(b),
            other => err(
                pos_of(expr),
                format!("condition must be a bool, got {}", other.type_name()),
            ),
        }
    }

    fn args(
        &self,
        args: &[Expr],
        scopes: &mut Vec<Scope>,
        depth: usize,
    ) -> Result<Vec<Value>, RuntimeError> {
        args.iter().map(|a| self.expr(a, scopes, depth)).collect()
    }

    fn expr(
        &self,
        expr: &Expr,
        scopes: &mut Vec<Scope>,
        depth: usize,
    ) -> Result<Value, RuntimeError> {
        match expr {
            Expr::Int(n) => Ok(Value::Int(*n)),
            Expr::Str(s) => Ok(Value::Str(s.clone())),
            Expr::Bool(b) => Ok(Value::Bool(*b)),
            Expr::Nil => Ok(Value::Nil),
            Expr::Var { name, pos } => match scopes.iter().rev().find_map(|s| s.get(name)) {
                Some(v) => Ok(v.clone()),
                None => err(*pos, format!("undefined variable `{name}`")),
            },
            Expr::Call(call) => {
                let args = self.args(&call.args, scopes, depth)?;
                self.call(&call.name, args, call.pos, depth)
            }
            Expr::Unary { op, expr, pos } => {
                let value = self.expr(expr, scopes, depth)?;
                match (op, value) {
                    (UnaryOp::Neg, Value::Int(n)) => n
                        .checked_neg()
                        .map(Value::Int)
                        .map_or_else(|| err(*pos, "integer overflow"), Ok),
                    (UnaryOp::Not, Value::Bool(b)) => Ok(Value::Bool(!b)),
                    // A closed, empty channel gives nil, like Go's zero value.
                    (UnaryOp::Recv, Value::Chan(c)) => Ok(c.recv().unwrap_or(Value::Nil)),
                    (op, v) => err(*pos, format!("cannot apply {op:?} to a {}", v.type_name())),
                }
            }
            Expr::Binary {
                op: BinaryOp::And,
                left,
                right,
                ..
            } => Ok(Value::Bool(
                self.condition(left, scopes, depth)? && self.condition(right, scopes, depth)?,
            )),
            Expr::Binary {
                op: BinaryOp::Or,
                left,
                right,
                ..
            } => Ok(Value::Bool(
                self.condition(left, scopes, depth)? || self.condition(right, scopes, depth)?,
            )),
            Expr::Binary {
                op,
                left,
                right,
                pos,
            } => {
                let l = self.expr(left, scopes, depth)?;
                let r = self.expr(right, scopes, depth)?;
                binary(*op, l, r, *pos)
            }
        }
    }
}

/// Binary operators other than `&&` and `||`. Pure.
fn binary(op: BinaryOp, l: Value, r: Value, pos: Pos) -> Result<Value, RuntimeError> {
    use BinaryOp::*;
    let overflow = || RuntimeError {
        msg: "integer overflow".into(),
        pos,
    };
    match (op, &l, &r) {
        (Eq, _, _) => Ok(Value::Bool(l.equals(&r))),
        (Ne, _, _) => Ok(Value::Bool(!l.equals(&r))),
        (Add, Value::Str(a), Value::Str(b)) => Ok(Value::Str(format!("{a}{b}").into())),
        (Div | Rem, Value::Int(_), Value::Int(0)) => err(pos, "division by zero"),
        (_, Value::Int(a), Value::Int(b)) => {
            let (a, b) = (*a, *b);
            let int = |v: Option<i64>| v.map(Value::Int).ok_or_else(overflow);
            match op {
                Add => int(a.checked_add(b)),
                Sub => int(a.checked_sub(b)),
                Mul => int(a.checked_mul(b)),
                Div => int(a.checked_div(b)),
                Rem => int(a.checked_rem(b)),
                Lt => Ok(Value::Bool(a < b)),
                Le => Ok(Value::Bool(a <= b)),
                Gt => Ok(Value::Bool(a > b)),
                Ge => Ok(Value::Bool(a >= b)),
                Eq | Ne | And | Or => unreachable!("handled above"),
            }
        }
        _ => err(
            pos,
            format!(
                "cannot use {op:?} on {} and {}",
                l.type_name(),
                r.type_name()
            ),
        ),
    }
}

fn pos_of(expr: &Expr) -> Pos {
    match expr {
        Expr::Var { pos, .. } | Expr::Unary { pos, .. } | Expr::Binary { pos, .. } => *pos,
        Expr::Call(call) => call.pos,
        _ => Pos::default(),
    }
}
