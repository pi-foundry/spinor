//! A tree-walking interpreter on top of spinor.
//!
//! Each spin evaluates the tree on its own stack, so `yield`, `sleep` and
//! channel operations simply call spinor and the whole Rust call chain of
//! that spin pauses. Spins may run on any worker thread, and may move
//! between threads at those points. They share no mutable data: every
//! value is copied, and channels are the only shared objects.

use std::collections::HashMap;
use std::fmt;
use std::io::Write;
use std::panic::{self, AssertUnwindSafe};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use crate::ast::*;
use crate::input::Input;
use crate::lexer::Pos;
use crate::native::{Ctx, ExitRequest, Library, Native, NativeConst, State};
use crate::value::{Func, Key, StructInfo, Value};

/// An error while running, or a thrown value on its way to a `catch`.
/// If nothing catches it, it stops the whole program, like a Go panic.
#[derive(Debug, Clone)]
pub struct RuntimeError {
    pub msg: String,
    pub pos: Pos,
    /// The value a `throw` threw, with its type. `None` for an error found
    /// by the runtime itself (division by zero and the like), which a
    /// `catch (Error e)` sees as an `Error` with area `"runtime"`.
    pub thrown: Option<Thrown>,
}

/// A value thrown by `throw`, with its type (catches match on the type).
#[derive(Debug, Clone)]
pub struct Thrown {
    pub ty: Type,
    pub value: Value,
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
        thrown: None,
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
    /// The program called `exit(code)` (or `abort()`, code 134).
    Exit {
        code: i32,
    },
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RunError::Runtime(e) => write!(f, "runtime error at {e}"),
            RunError::Deadlock { blocked } => {
                write!(f, "all spins are asleep - deadlock! ({blocked} blocked)")
            }
            RunError::Spinor(e) => write!(f, "{e}"),
            RunError::Exit { code } => write!(f, "exit status {code}"),
        }
    }
}

impl std::error::Error for RunError {}

/// Settings for one run.
#[derive(Clone)]
pub struct Options {
    /// Bytes of stack per spin (default 8 MiB, like a C thread). The OS
    /// backs only the pages a spin touches.
    pub stack_size: usize,
    /// Stack bytes kept free: a call that would leave less than this fails
    /// with a clean "stack overflow" error instead of hitting the guard page.
    pub stack_reserve: usize,
    /// Worker threads (default: one per CPU). 1 gives a fixed order.
    pub workers: usize,
    /// Where `scanf` and `getchar` read; `None` means standard input.
    pub input: Option<Arc<Input>>,
    /// The program's command-line arguments, its own name first, for
    /// `argc` and `argv`. Empty gives a single `"spine"`.
    pub args: Vec<String>,
}

impl fmt::Debug for Options {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Options")
            .field("stack_size", &self.stack_size)
            .field("stack_reserve", &self.stack_reserve)
            .field("workers", &self.workers)
            .field("input", &self.input.as_ref().map(|_| "custom"))
            .field("args", &self.args)
            .finish()
    }
}

impl Default for Options {
    fn default() -> Self {
        Options {
            stack_size: 8 * 1024 * 1024,
            // One call of a Spine function takes many Rust frames: about 40 KiB
            // in a debug build, and a stdlib call inside it (`print`) goes
            // deeper, more so on ARM64. 64 KiB was too little there; 128 KiB
            // of an 8 MiB stack leaves room for all of it.
            stack_reserve: 128 * 1024,
            workers: std::thread::available_parallelism().map_or(1, |n| n.get()),
            input: None,
            args: Vec::new(),
        }
    }
}

/// Where `print` writes. Shared by all spins on all threads.
pub type Output = Arc<Mutex<dyn Write + Send>>;

struct Inner {
    functions: HashMap<String, Function>,
    natives: HashMap<String, Native>,
    input: Arc<Input>,
    structs: HashMap<String, (Arc<StructInfo>, Vec<Type>)>,
    out: Output,
    stack_reserve: usize,
    args: Vec<String>,
    state: State,
    /// The library's constants and the program's own, in order.
    constants: Vec<NativeConst>,
    program_globals: Vec<Global>,
    /// Their values, set once by the main spin before `main` runs.
    globals: OnceLock<HashMap<String, Value>>,
}

/// Cheap to clone: every spin holds one.
#[derive(Clone)]
struct Interp(Arc<Inner>);

enum Flow {
    Normal,
    Return(Value),
    Break,
    Continue,
}

type Scope = HashMap<String, Value>;

/// The scope entry that holds the exception a `catch` handles, for
/// `throw;`. Not a valid Spine name, so programs cannot see it.
const CAUGHT: &str = "#caught";

/// Run a checked program. `main` and every spin must finish.
pub fn run(program: &Program, out: Output, options: &Options) -> Result<(), RunError> {
    run_with(program, &Library::new(), out, options)
}

/// Run a program checked with [`crate::compile_with`] and this library.
pub fn run_with(
    program: &Program,
    lib: &Library,
    out: Output,
    options: &Options,
) -> Result<(), RunError> {
    let structs = program
        .structs
        .iter()
        .map(|s| {
            let info = StructInfo {
                name: s.name.clone(),
                fields: s.fields.iter().map(|(f, _)| f.clone()).collect(),
            };
            let types = s.fields.iter().map(|(_, t)| t.clone()).collect();
            (s.name.clone(), (Arc::new(info), types))
        })
        .collect();
    let functions = program
        .functions
        .iter()
        .map(|f| (f.name.clone(), f.clone()))
        .collect();
    let interp = Interp(Arc::new(Inner {
        functions,
        natives: lib.natives.clone(),
        input: options
            .input
            .clone()
            .unwrap_or_else(|| Arc::new(Input::stdin())),
        structs,
        out,
        stack_reserve: options.stack_reserve,
        args: if options.args.is_empty() {
            vec!["spine".into()]
        } else {
            options.args.clone()
        },
        state: State::default(),
        constants: lib.constants.clone(),
        program_globals: program.globals.clone(),
        globals: OnceLock::new(),
    }));
    let config = spinor::Config::default()
        .stack_size(options.stack_size)
        .workers(options.workers);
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
            if let Err(error) = interp.init_globals() {
                panic::resume_unwind(Box::new(error));
            }
            interp.spin_body("main", Vec::new(), main_pos)
        })
    }));
    match result {
        Ok(Ok(())) => Ok(()),
        Ok(Err(spinor::RunError::Deadlock { blocked })) => Err(RunError::Deadlock { blocked }),
        Ok(Err(other)) => Err(RunError::Spinor(other)),
        Err(payload) => match payload.downcast::<RuntimeError>() {
            Ok(error) => Err(RunError::Runtime(*error)),
            Err(payload) => match payload.downcast::<ExitRequest>() {
                Ok(exit) => Err(RunError::Exit { code: exit.0 }),
                Err(payload) => panic::resume_unwind(payload),
            },
        },
    }
}

impl Interp {
    /// Work out every constant, in order, before `main` runs: each may use
    /// the ones before it.
    fn init_globals(&self) -> Result<(), RuntimeError> {
        let mut scope = Scope::new();
        for k in &self.0.constants {
            let mut ctx = Ctx {
                out: &self.0.out,
                input: &self.0.input,
                structs: &self.0.structs,
                outs: Vec::new(),
                args: &self.0.args,
                state: &self.0.state,
                ret: Some(&k.ty),
                caller: None,
                pending: None,
            };
            scope.insert(k.name.clone(), (k.init)(&mut ctx));
        }
        let mut scopes = vec![scope];
        for g in &self.0.program_globals {
            let value = self.expr(&g.value, &mut scopes)?;
            scopes[0].insert(g.name.clone(), value);
        }
        let _ = self.0.globals.set(scopes.pop().unwrap_or_default());
        Ok(())
    }

    /// The body of a spin: call the function, and turn an error into a
    /// panic that ends the run.
    fn spin_body(&self, name: &str, args: Vec<Value>, pos: Pos) {
        if let Err(error) = self.call(name, args, pos) {
            panic::resume_unwind(Box::new(error));
        }
    }

    /// `Error{area: area, msg: msg}`
    fn error_value(&self, area: &str, msg: &str) -> Value {
        let (info, _) = &self.0.structs["Error"];
        Value::Struct(
            Arc::clone(info),
            vec![Value::Str(area.into()), Value::Str(msg.into())],
        )
    }

    /// A thrown `Error`, as the runtime and the stdlib throw them.
    fn error(&self, area: &str, msg: String, pos: Pos) -> RuntimeError {
        RuntimeError {
            thrown: Some(Thrown {
                ty: Type::Struct("Error".into()),
                value: self.error_value(area, &msg),
            }),
            msg,
            pos,
        }
    }

    fn zero(&self, ty: &Type) -> Value {
        match ty {
            Type::Int => Value::Int(0),
            Type::Float => Value::Float(0.0),
            Type::Char => Value::Char('\0'),
            Type::Bool => Value::Bool(false),
            Type::Str => Value::Str("".into()),
            // The checker rejects channels without a value; this is only
            // reached by `<-` on a closed `chan chan T`.
            Type::Chan(_) => Value::Chan(spinor::Chan::new(0)),
            Type::Tuple(items) => Value::Tuple(items.iter().map(|t| self.zero(t)).collect()),
            Type::Optional(_) | Type::Nil => Value::Nil,
            Type::List(_) => Value::List(Arc::default()),
            Type::Dict(..) => Value::Dict(Arc::default()),
            Type::Set(_) => Value::Set(Arc::default()),
            // Only in stdlib signatures, never a variable's type; a
            // function variable always has a value.
            Type::Var(_) | Type::Any | Type::Func(..) => Value::Nil,
            // A handle has no zero value; the checker never asks for one.
            Type::Struct(name) if !self.0.structs.contains_key(name) => Value::Nil,
            Type::Struct(name) => {
                let (info, types) = &self.0.structs[name];
                Value::Struct(
                    Arc::clone(info),
                    types.iter().map(|t| self.zero(t)).collect(),
                )
            }
        }
    }

    /// `for (T x in c)`: receive until `c` is closed and empty. Kept out
    /// of `stmt` so the frame of every recursive call stays small.
    #[inline(never)]
    fn for_in_chan(
        &self,
        ch: &spinor::Chan<Value>,
        name: &str,
        body: &[Stmt],
        scopes: &mut Vec<Scope>,
    ) -> Result<Flow, RuntimeError> {
        while let Some(item) = ch.recv() {
            scopes.push(Scope::from([(name.to_string(), item)]));
            let flow = self.block(body, scopes);
            scopes.pop();
            match flow? {
                Flow::Return(v) => return Ok(Flow::Return(v)),
                Flow::Break => break,
                Flow::Normal | Flow::Continue => {}
            }
            spinor::maybe_yield();
        }
        Ok(Flow::Normal)
    }

    fn call(&self, name: &str, args: Vec<Value>, pos: Pos) -> Result<Value, RuntimeError> {
        spinor::maybe_yield();
        let Some(f) = self.0.functions.get(name) else {
            if let Some(native) = self.0.natives.get(name) {
                return self.native(native, args, pos, None).0;
            }
            return err(pos, format!("unknown function `{name}`"));
        };
        // Like Go's stack check in every function prologue, but we cannot
        // grow the stack, so we stop with an error instead.
        if spinor::stack_remaining().is_some_and(|left| left < self.0.stack_reserve) {
            return err(pos, format!("stack overflow in a call to `{name}`"));
        }
        let scope: Scope = f.params.iter().map(|p| p.name.clone()).zip(args).collect();
        let mut scopes = vec![scope];
        match self.stmts(&f.body, &mut scopes)? {
            Flow::Return(v) => Ok(v),
            // The checker requires `return;`; a function with no return
            // type returns this placeholder, which is never used. The
            // checker also keeps `break` and `continue` inside loops.
            Flow::Normal | Flow::Break | Flow::Continue => Ok(Value::Bool(false)),
        }
    }

    /// Call a function value: a named function, or a `func` literal with
    /// the values it copied.
    pub(crate) fn call_value(
        &self,
        f: &Value,
        args: Vec<Value>,
        pos: Pos,
    ) -> Result<Value, RuntimeError> {
        let Value::Func(func) = f else {
            return err(pos, format!("cannot call {}", f.type_name()));
        };
        match &**func {
            Func::Named(name) => self.call(name, args, pos),
            Func::Closure {
                params,
                body,
                captured,
            } => {
                spinor::maybe_yield();
                if spinor::stack_remaining().is_some_and(|left| left < self.0.stack_reserve) {
                    return err(pos, "stack overflow in a call of a func literal");
                }
                let outer: Scope = captured.iter().cloned().collect();
                let scope: Scope = params.iter().cloned().zip(args).collect();
                let mut scopes = vec![outer, scope];
                match self.stmts(body, &mut scopes)? {
                    Flow::Return(v) => Ok(v),
                    Flow::Normal | Flow::Break | Flow::Continue => Ok(Value::Bool(false)),
                }
            }
        }
    }

    /// Run a stdlib function; also give back what it stored for its `&`
    /// arguments.
    /// The arguments of a stdlib call. A fixed `&` parameter's variable is
    /// moved out (after the other arguments are evaluated, since they may
    /// read it), so the function can change it without a copy; the
    /// function stores it back.
    fn native_args(
        &self,
        native: &Native,
        call: &Call,
        scopes: &mut Vec<Scope>,
    ) -> Result<Vec<Value>, RuntimeError> {
        let moved = |i: usize| native.sig.out_params.get(i).copied().unwrap_or(false);
        let mut args = Vec::with_capacity(call.args.len());
        for (i, arg) in call.args.iter().enumerate() {
            args.push(if moved(i) {
                Value::Nil
            } else {
                self.expr(arg, scopes)?
            });
        }
        for (i, arg) in call.args.iter().enumerate() {
            if moved(i)
                && let Some(place) = as_place(arg)
            {
                let steps = self.steps(&place, scopes)?;
                let slot = slot_mut(scopes, &place, &steps, false)?;
                args[i] = std::mem::replace(slot, Value::Nil);
            }
        }
        Ok(args)
    }

    /// Run a stdlib function. The values it stores into `&` arguments come
    /// back even when it fails, since a moved variable must be put back.
    fn native(
        &self,
        native: &Native,
        args: Vec<Value>,
        pos: Pos,
        ret: Option<&Type>,
    ) -> (Result<Value, RuntimeError>, Vec<Option<Value>>) {
        let caller = |f: &Value, args: Vec<Value>| self.call_value(f, args, pos);
        let mut ctx = Ctx {
            out: &self.0.out,
            input: &self.0.input,
            structs: &self.0.structs,
            outs: vec![None; args.len()],
            args: &self.0.args,
            state: &self.0.state,
            ret,
            caller: Some(&caller),
            pending: None,
        };
        // A panic in a Rust function becomes an Error the program can
        // catch, instead of ending the run. `exit` and `abort` go on up.
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            (native.func)(&mut ctx, args)
        }));
        let pending = ctx.pending.take();
        let value = match result {
            // What a function value threw goes on as it was thrown.
            Ok(Err(_)) if pending.is_some() => Err(pending.expect("checked")),
            Ok(result) => result.map_err(|e| self.error(&e.area, e.msg, pos)),
            Err(payload) if payload.is::<ExitRequest>() => std::panic::resume_unwind(payload),
            Err(payload) => {
                let why = payload
                    .downcast_ref::<&str>()
                    .map(|s| s.to_string())
                    .or_else(|| payload.downcast_ref::<String>().cloned())
                    .unwrap_or_else(|| "no message".into());
                Err(self.error(
                    "native",
                    format!("a Rust function failed (it panicked: {why})"),
                    pos,
                ))
            }
        };
        (value, ctx.outs)
    }

    fn builtin(&self, call: &Call, scopes: &mut Vec<Scope>) -> Result<Option<Value>, RuntimeError> {
        let pos = call.pos;
        let value = match call.name.as_str() {
            "print" => {
                let args = self.args(&call.args, scopes)?;
                let line = args
                    .iter()
                    .map(|v| v.to_string())
                    .collect::<Vec<_>>()
                    .join(" ");
                let mut out = self.0.out.lock().unwrap_or_else(|e| e.into_inner());
                if writeln!(out, "{line}").and_then(|_| out.flush()).is_err() {
                    return err(pos, "cannot write output");
                }
                Value::Bool(false)
            }
            "sleep" => match self.expr(&call.args[0], scopes)? {
                Value::Int(ms) if ms >= 0 => {
                    spinor::sleep(Duration::from_millis(ms as u64));
                    Value::Bool(false)
                }
                other => return err(pos, format!("sleep needs milliseconds >= 0, got {other:?}")),
            },
            "chan" => match self.expr(&call.args[0], scopes)? {
                Value::Int(cap) if cap >= 0 => Value::Chan(spinor::Chan::new(cap as usize)),
                other => return err(pos, format!("chan needs a size >= 0, got {other:?}")),
            },
            "close" => match self.expr(&call.args[0], scopes)? {
                Value::Chan(c) => match c.close() {
                    Ok(()) => Value::Bool(false),
                    Err(e) => return err(pos, e.to_string()),
                },
                other => {
                    return err(
                        pos,
                        format!("close needs a channel, got a {}", other.type_name()),
                    );
                }
            },
            "len" => match self.expr(&call.args[0], scopes)? {
                Value::Str(s) => Value::Int(s.chars().count() as i64),
                Value::Chan(c) => Value::Int(c.len() as i64),
                Value::List(items) => Value::Int(items.len() as i64),
                Value::Dict(entries) => Value::Int(entries.len() as i64),
                Value::Set(items) => Value::Int(items.len() as i64),
                other => {
                    return err(
                        pos,
                        format!("len needs a string or channel, got a {}", other.type_name()),
                    );
                }
            },
            "recv" => {
                let Value::Chan(c) = self.expr(&call.args[0], scopes)? else {
                    return err(pos, "recv needs a channel");
                };
                let place = as_place(&call.args[1]).ok_or(RuntimeError {
                    thrown: None,
                    msg: "recv needs a variable".into(),
                    pos,
                })?;
                match c.recv() {
                    Some(v) => {
                        self.assign(&place, v, scopes)?;
                        Value::Bool(true)
                    }
                    // Closed and empty: the variable keeps its value.
                    None => Value::Bool(false),
                }
            }
            "append" => {
                let collection = self.expr(&call.args[0], scopes)?;
                let item = self.expr(&call.args[1], scopes)?;
                append(collection, item, pos)?
            }
            "has" => {
                let collection = self.expr(&call.args[0], scopes)?;
                let item = self.expr(&call.args[1], scopes)?;
                Value::Bool(match (&collection, &item) {
                    (Value::List(items), _) => items.iter().any(|v| v.equals(&item)),
                    (Value::Set(items), _) => items.contains(&Key(item)),
                    (Value::Dict(entries), _) => entries.contains_key(&Key(item)),
                    (Value::Str(s), Value::Str(part)) => s.contains(&**part),
                    _ => {
                        return err(
                            pos,
                            format!("has needs a collection, got a {}", collection.type_name()),
                        );
                    }
                })
            }
            "delete" => {
                let Some(place) = as_place(&call.args[0]) else {
                    return err(pos, "delete needs a variable");
                };
                let item = self.expr(&call.args[1], scopes)?;
                let steps = self.steps(&place, scopes)?;
                let slot = slot_mut(scopes, &place, &steps, false)?;
                match slot {
                    Value::Dict(entries) => {
                        Arc::make_mut(entries).remove(&Key(item));
                    }
                    Value::Set(items) => {
                        Arc::make_mut(items).remove(&Key(item));
                    }
                    Value::List(items) => {
                        let i = list_index(&item, items.len(), pos)?;
                        Arc::make_mut(items).remove(i);
                    }
                    other => {
                        return err(
                            pos,
                            format!("delete needs a collection, got a {}", other.type_name()),
                        );
                    }
                }
                Value::Bool(false)
            }
            _ => return Ok(None),
        };
        Ok(Some(value))
    }

    /// The steps of a place, with each index evaluated.
    fn steps(
        &self,
        place: &Place,
        scopes: &mut Vec<Scope>,
    ) -> Result<Vec<StepValue>, RuntimeError> {
        place
            .path
            .iter()
            .map(|step| match step {
                Step::Field(name) => Ok(StepValue::Field(name.clone())),
                Step::Index(e) => Ok(StepValue::Index(self.expr(e, scopes)?)),
            })
            .collect()
    }

    fn stmts(&self, stmts: &[Stmt], scopes: &mut Vec<Scope>) -> Result<Flow, RuntimeError> {
        for stmt in stmts {
            match self.stmt(stmt, scopes)? {
                Flow::Normal => {}
                other => return Ok(other),
            }
        }
        Ok(Flow::Normal)
    }

    fn block(&self, stmts: &[Stmt], scopes: &mut Vec<Scope>) -> Result<Flow, RuntimeError> {
        scopes.push(Scope::new());
        let result = self.stmts(stmts, scopes);
        scopes.pop();
        result
    }

    fn assign(
        &self,
        place: &Place,
        value: Value,
        scopes: &mut Vec<Scope>,
    ) -> Result<(), RuntimeError> {
        let steps = self.steps(place, scopes)?;
        *slot_mut(scopes, place, &steps, true)? = value;
        Ok(())
    }

    fn stmt(&self, stmt: &Stmt, scopes: &mut Vec<Scope>) -> Result<Flow, RuntimeError> {
        match stmt {
            Stmt::Decl {
                ty, name, value, ..
            } => {
                let value = match value {
                    Some(e) => self.expr(e, scopes)?,
                    None => self.zero(ty),
                };
                if let Some(scope) = scopes.last_mut() {
                    scope.insert(name.clone(), value);
                }
            }
            Stmt::DeclTuple { vars, value, pos } => {
                let Value::Tuple(values) = self.expr(value, scopes)? else {
                    return err(*pos, "expected a tuple");
                };
                if let Some(scope) = scopes.last_mut() {
                    for ((_, name), value) in vars.iter().zip(values) {
                        scope.insert(name.clone(), value);
                    }
                }
            }
            Stmt::Assign { target, value, .. } => {
                // `xs = append(xs, x)` grows `xs` in place instead of
                // copying it. Only `x` can have effects, so it goes first.
                if let Expr::Call(call) = value
                    && call.name == "append"
                    && target.path.is_empty()
                    && matches!(&call.args[0], Expr::Var { name, .. } if *name == target.name)
                {
                    let item = self.expr(&call.args[1], scopes)?;
                    let slot = slot_mut(scopes, target, &[], false)?;
                    let collection = std::mem::replace(slot, Value::Nil);
                    *slot = append(collection, item, call.pos)?;
                    return Ok(Flow::Normal);
                }
                let value = self.expr(value, scopes)?;
                self.assign(target, value, scopes)?;
            }
            Stmt::If {
                cond,
                then,
                otherwise,
            } => {
                if self.condition(cond, scopes)? {
                    return self.block(then, scopes);
                } else if let Some(otherwise) = otherwise {
                    return self.block(otherwise, scopes);
                }
            }
            Stmt::While { cond, body } => {
                while self.condition(cond, scopes)? {
                    match self.block(body, scopes)? {
                        Flow::Return(v) => return Ok(Flow::Return(v)),
                        Flow::Break => break,
                        Flow::Normal | Flow::Continue => {}
                    }
                    // A safe point: a busy loop cannot hold a worker forever.
                    spinor::maybe_yield();
                }
            }
            Stmt::For {
                init,
                cond,
                step,
                body,
            } => {
                scopes.push(Scope::new());
                let result = self.for_loop(
                    init.as_deref(),
                    cond.as_ref(),
                    step.as_deref(),
                    body,
                    scopes,
                );
                scopes.pop();
                return result;
            }
            Stmt::ForIn {
                name,
                iter,
                body,
                pos,
                ..
            } => {
                // The collection is read once; changing it in the body does
                // not change the loop. A channel is read until it is closed
                // and empty, like Go's `for x := range ch`.
                let items: Vec<Value> = match self.expr(iter, scopes)? {
                    Value::Chan(ch) => return self.for_in_chan(&ch, name, body, scopes),
                    Value::List(items) => items.iter().cloned().collect(),
                    Value::Set(items) => items.iter().map(|k| k.0.clone()).collect(),
                    Value::Dict(entries) => entries.keys().map(|k| k.0.clone()).collect(),
                    Value::Str(s) => s.chars().map(Value::Char).collect(),
                    other => return err(*pos, format!("cannot loop over a {}", other.type_name())),
                };
                for item in items {
                    scopes.push(Scope::from([(name.clone(), item)]));
                    let flow = self.block(body, scopes);
                    scopes.pop();
                    match flow? {
                        Flow::Return(v) => return Ok(Flow::Return(v)),
                        Flow::Break => break,
                        Flow::Normal | Flow::Continue => {}
                    }
                    spinor::maybe_yield();
                }
            }
            Stmt::Break { .. } => return Ok(Flow::Break),
            Stmt::Throw {
                value: Some(value),
                ty,
                pos,
            } => {
                let value = self.expr(value, scopes)?;
                let ty = ty.clone().expect("the checker records the thrown type");
                return Err(RuntimeError {
                    msg: format!("uncaught exception: {value}"),
                    pos: *pos,
                    thrown: Some(Thrown { ty, value }),
                });
            }
            Stmt::Throw {
                value: None, pos, ..
            } => {
                // `throw;` throws the value its catch is handling again.
                return match scopes.iter().rev().find_map(|s| s.get(CAUGHT)) {
                    Some(Value::Caught(e)) => Err((**e).clone()),
                    _ => err(*pos, "`throw;` outside a catch"),
                };
            }
            Stmt::Try { body, catches, .. } => {
                let error = match self.block(body, scopes) {
                    Ok(flow) => return Ok(flow),
                    Err(error) => error,
                };
                let (ty, value) = match &error.thrown {
                    Some(t) => (t.ty.clone(), t.value.clone()),
                    None => (
                        Type::Struct("Error".into()),
                        self.error_value("runtime", &error.msg),
                    ),
                };
                let Some(catch) = catches
                    .iter()
                    .find(|c| c.ty.as_ref().is_none_or(|t| *t == ty))
                else {
                    return Err(error);
                };
                let mut scope = Scope::new();
                if let Some(name) = &catch.name {
                    scope.insert(name.clone(), value);
                }
                scope.insert(CAUGHT.into(), Value::Caught(Arc::new(error)));
                scopes.push(scope);
                let result = self.block(&catch.body, scopes);
                scopes.pop();
                return result;
            }
            Stmt::Continue { .. } => return Ok(Flow::Continue),
            Stmt::Return { value, .. } => {
                let value = match value {
                    Some(e) => self.expr(e, scopes)?,
                    None => Value::Bool(false),
                };
                return Ok(Flow::Return(value));
            }
            Stmt::Spin { call } => {
                // Like Go's `go`, the arguments are evaluated (copied) by the parent.
                let args = self.args(&call.args, scopes)?;
                let (me, name, pos) = (self.clone(), call.name.clone(), call.pos);
                // `spin f(x)` with `f` a variable holding a function.
                if let Some(f @ Value::Func(_)) = scopes.iter().rev().find_map(|s| s.get(&name)) {
                    let f = f.clone();
                    spinor::spin(move || {
                        if let Err(e) = me.call_value(&f, args, pos) {
                            panic::resume_unwind(Box::new(e));
                        }
                    });
                } else if self.0.functions.contains_key(&name) {
                    spinor::spin(move || me.spin_body(&name, args, pos));
                } else {
                    // A built-in: evaluate it in its own spin with the copied
                    // arguments bound to temporary names.
                    let tmp: Vec<Expr> = (0..args.len())
                        .map(|i| Expr::Var {
                            name: format!("arg{i}"),
                            pos,
                        })
                        .collect();
                    let scope: Scope = args
                        .into_iter()
                        .enumerate()
                        .map(|(i, v)| (format!("arg{i}"), v))
                        .collect();
                    let call = Call {
                        name,
                        args: tmp,
                        pos,
                        ret: None,
                    };
                    spinor::spin(move || {
                        if let Err(e) = me.expr(&Expr::Call(call), &mut vec![scope]) {
                            panic::resume_unwind(Box::new(e));
                        }
                    });
                }
            }
            Stmt::Yield { .. } => spinor::yield_now(),
            Stmt::Send { chan, value, pos } => {
                let chan = self.expr(chan, scopes)?;
                let value = self.expr(value, scopes)?;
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
                self.expr(expr, scopes)?;
            }
            Stmt::Block(stmts) => return self.block(stmts, scopes),
        }
        Ok(Flow::Normal)
    }

    /// The body of a `for`, inside the loop's own scope.
    fn for_loop(
        &self,
        init: Option<&Stmt>,
        cond: Option<&Expr>,
        step: Option<&Stmt>,
        body: &[Stmt],
        scopes: &mut Vec<Scope>,
    ) -> Result<Flow, RuntimeError> {
        if let Some(init) = init {
            self.stmt(init, scopes)?;
        }
        loop {
            if let Some(cond) = cond
                && !self.condition(cond, scopes)?
            {
                break;
            }
            match self.block(body, scopes)? {
                Flow::Return(v) => return Ok(Flow::Return(v)),
                Flow::Break => break,
                Flow::Normal | Flow::Continue => {}
            }
            if let Some(step) = step {
                self.stmt(step, scopes)?;
            }
            spinor::maybe_yield();
        }
        Ok(Flow::Normal)
    }

    fn condition(&self, expr: &Expr, scopes: &mut Vec<Scope>) -> Result<bool, RuntimeError> {
        match self.expr(expr, scopes)? {
            Value::Bool(b) => Ok(b),
            other => err(
                expr.pos(),
                format!("condition must be a bool, got a {}", other.type_name()),
            ),
        }
    }

    fn args(&self, args: &[Expr], scopes: &mut Vec<Scope>) -> Result<Vec<Value>, RuntimeError> {
        args.iter().map(|a| self.expr(a, scopes)).collect()
    }

    fn expr(&self, expr: &Expr, scopes: &mut Vec<Scope>) -> Result<Value, RuntimeError> {
        match expr {
            Expr::Int(n, _) => Ok(Value::Int(*n)),
            Expr::Float(x, _) => Ok(Value::Float(*x)),
            Expr::Tuple { items, .. } => Ok(Value::Tuple(self.args(items, scopes)?)),
            Expr::Char(c, _) => Ok(Value::Char(*c)),
            Expr::Cast { to, expr, pos } => match self.expr(expr, scopes)? {
                Value::Nil if !matches!(to, Type::Optional(_) | Type::Nil) => {
                    Err(self.error("nil", format!("nil cannot be cast to {to}"), *pos))
                }
                value => cast(value, to, *pos),
            },
            Expr::Nil(_) => Ok(Value::Nil),
            Expr::Interp(parts, pos) => {
                let mut out = String::new();
                for part in parts {
                    match part {
                        InterpExpr::Text(text) => out.push_str(text),
                        // The width is part of the C format.
                        InterpExpr::Hole {
                            expr,
                            format: Some((_, c_format)),
                            ..
                        } => {
                            let value = self.expr(expr, scopes)?;
                            let text = crate::format::sprintf(c_format, &[value])
                                .map_err(|msg| self.error("format", msg, *pos))?;
                            out.push_str(&text);
                        }
                        InterpExpr::Hole {
                            expr,
                            width,
                            format: None,
                        } => {
                            let text = self.expr(expr, scopes)?.to_string();
                            let w = width.map_or(0, |w| w.unsigned_abs() as usize);
                            let pad = w.saturating_sub(text.chars().count());
                            if width.is_some_and(|w| w < 0) {
                                out.push_str(&text);
                                out.extend(std::iter::repeat_n(' ', pad));
                            } else {
                                out.extend(std::iter::repeat_n(' ', pad));
                                out.push_str(&text);
                            }
                        }
                    }
                }
                Ok(Value::Str(out.into()))
            }
            Expr::List { items, .. } => Ok(Value::List(Arc::new(self.args(items, scopes)?))),
            Expr::Set { items, .. } => Ok(Value::Set(Arc::new(
                self.args(items, scopes)?.into_iter().map(Key).collect(),
            ))),
            Expr::Dict { entries, .. } => {
                let mut map = std::collections::BTreeMap::new();
                for (k, v) in entries {
                    let k = self.expr(k, scopes)?;
                    let v = self.expr(v, scopes)?;
                    map.insert(Key(k), v);
                }
                Ok(Value::Dict(Arc::new(map)))
            }
            Expr::Index {
                expr,
                index,
                zero,
                pos,
            } => {
                let base = self.expr(expr, scopes)?;
                let index = self.expr(index, scopes)?;
                match base {
                    Value::List(items) => Ok(items[list_index(&index, items.len(), *pos)?].clone()),
                    Value::Str(s) => {
                        let count = s.chars().count();
                        let i = list_index(&index, count, *pos)?;
                        Ok(Value::Char(s.chars().nth(i).unwrap_or('\0')))
                    }
                    Value::Dict(entries) => match entries.get(&Key(index)) {
                        Some(v) => Ok(v.clone()),
                        // A missing key reads as the zero value, as in Go.
                        None => match zero {
                            Some(t) => Ok(self.zero(t)),
                            None => err(*pos, "key not found"),
                        },
                    },
                    other => err(*pos, format!("cannot index a {}", other.type_name())),
                }
            }
            Expr::Str(s, _) => Ok(Value::Str(s.clone())),
            Expr::Bool(b, _) => Ok(Value::Bool(*b)),
            Expr::Var { name, pos } => match scopes
                .iter()
                .rev()
                .find_map(|s| s.get(name))
                .or_else(|| self.0.globals.get().and_then(|g| g.get(name)))
            {
                Some(v) => Ok(v.clone()),
                // A named function used as a value.
                None if self.0.functions.contains_key(name) => {
                    Ok(Value::Func(Arc::new(Func::Named(name.clone()))))
                }
                None => err(*pos, format!("undeclared variable `{name}`")),
            },
            Expr::Lambda(l) => {
                let mut captured = Vec::with_capacity(l.captures.len());
                for name in &l.captures {
                    let Some(v) = scopes.iter().rev().find_map(|s| s.get(name)) else {
                        return err(l.pos, format!("undeclared variable `{name}`"));
                    };
                    captured.push((name.clone(), v.clone()));
                }
                Ok(Value::Func(Arc::new(Func::Closure {
                    params: l.params.iter().map(|p| p.name.clone()).collect(),
                    body: Arc::clone(&l.body),
                    captured,
                })))
            }
            Expr::Apply { callee, args, pos } => {
                let f = self.expr(callee, scopes)?;
                let args = self.args(args, scopes)?;
                self.call_value(&f, args, *pos)
            }
            Expr::Call(call) => {
                if let Some(v) = self.builtin(call, scopes)? {
                    return Ok(v);
                }
                if !self.0.functions.contains_key(&call.name)
                    && let Some(native) = self.0.natives.get(&call.name)
                {
                    let args = self.native_args(native, call, scopes)?;
                    spinor::maybe_yield();
                    let (value, outs) = self.native(native, args, call.pos, call.ret.as_ref());
                    for (arg, out) in call.args.iter().zip(outs) {
                        if let (Some(out), Some(place)) = (out, as_place(arg)) {
                            self.assign(&place, out, scopes)?;
                        }
                    }
                    return value;
                }
                let args = self.args(&call.args, scopes)?;
                self.call(&call.name, args, call.pos)
            }
            Expr::AddrOf { pos, .. } => err(*pos, "`&` outside a call that stores into it"),
            Expr::Field { expr, field, pos } => {
                let base = self.expr(expr, scopes)?;
                match base.field(field) {
                    Some(v) => Ok(v.clone()),
                    None => err(
                        *pos,
                        format!("a {} has no field `{field}`", base.type_name()),
                    ),
                }
            }
            Expr::StructLit { name, fields, pos } => {
                let Some((info, types)) = self.0.structs.get(name) else {
                    return err(*pos, format!("unknown struct `{name}`"));
                };
                let mut values: Vec<Value> = types.iter().map(|t| self.zero(t)).collect();
                for (field, e) in fields {
                    let value = self.expr(e, scopes)?;
                    match info.fields.iter().position(|f| f == field) {
                        Some(i) => values[i] = value,
                        None => {
                            return err(*pos, format!("struct `{name}` has no field `{field}`"));
                        }
                    }
                }
                Ok(Value::Struct(Arc::clone(info), values))
            }
            Expr::Unary { op, expr, pos } => match (op, self.expr(expr, scopes)?) {
                (UnaryOp::Neg, Value::Int(n)) => match n.checked_neg() {
                    Some(v) => Ok(Value::Int(v)),
                    None => err(*pos, "integer overflow"),
                },
                (UnaryOp::Neg, Value::Float(x)) => Ok(Value::Float(-x)),
                (UnaryOp::Not, Value::Bool(b)) => Ok(Value::Bool(!b)),
                (UnaryOp::BitNot, Value::Int(n)) => Ok(Value::Int(!n)),
                (_, v) => err(*pos, format!("cannot apply {op:?} to a {}", v.type_name())),
            },
            Expr::Recv { chan, elem, pos } => match self.expr(chan, scopes)? {
                // A closed, empty channel gives the zero value, like Go.
                Value::Chan(c) => Ok(c
                    .recv()
                    .unwrap_or_else(|| elem.as_ref().map_or(Value::Int(0), |t| self.zero(t)))),
                other => err(*pos, format!("cannot receive from a {}", other.type_name())),
            },
            Expr::Binary {
                op: BinaryOp::And,
                left,
                right,
                ..
            } => Ok(Value::Bool(
                self.condition(left, scopes)? && self.condition(right, scopes)?,
            )),
            Expr::Binary {
                op: BinaryOp::Or,
                left,
                right,
                ..
            } => Ok(Value::Bool(
                self.condition(left, scopes)? || self.condition(right, scopes)?,
            )),
            Expr::Binary {
                op,
                left,
                right,
                pos,
            } => {
                let l = self.expr(left, scopes)?;
                let r = self.expr(right, scopes)?;
                binary(*op, l, r, *pos)
            }
        }
    }
}

/// Binary operators other than `&&` and `||`. Pure.
/// `(T) value`. The checker allows only the casts handled here.
fn cast(value: Value, to: &Type, pos: Pos) -> Result<Value, RuntimeError> {
    let out = match (value, to) {
        (v, Type::Optional(inner)) if !matches!(v, Value::Nil) => return cast(v, inner, pos),
        (Value::Nil, Type::Optional(_) | Type::Nil) => Value::Nil,
        (v @ Value::Int(_), Type::Int)
        | (v @ Value::Float(_), Type::Float)
        | (v @ Value::Char(_), Type::Char)
        | (v @ Value::Bool(_), Type::Bool)
        | (v @ Value::Str(_), Type::Str) => v,
        (Value::Int(n), Type::Float) => Value::Float(n as f64),
        (Value::Char(c), Type::Int) => Value::Int(i64::from(u32::from(c))),
        (Value::Char(c), Type::Float) => Value::Float(f64::from(u32::from(c))),
        (Value::Bool(b), Type::Int) => Value::Int(i64::from(b)),
        // Like C, toward zero; unlike C, a value that does not fit is an error.
        (Value::Float(x), Type::Int) => Value::Int(float_to_int(x, pos)?),
        (Value::Int(n), Type::Char) => Value::Char(int_to_char(n, pos)?),
        (Value::Float(x), Type::Char) => Value::Char(int_to_char(float_to_int(x, pos)?, pos)?),
        (v @ (Value::Int(_) | Value::Float(_) | Value::Char(_) | Value::Bool(_)), Type::Str) => {
            Value::Str(v.to_string().into())
        }
        // Taking the value out of an optional: `(Node) next`, `(File) f`.
        (v @ Value::Struct(..), Type::Struct(name)) if v.type_name() == *name => v,
        (Value::Handle(h), Type::Struct(name)) if *h.kind == **name => Value::Handle(h),
        (v @ Value::List(_), Type::List(_))
        | (v @ Value::Dict(_), Type::Dict(..))
        | (v @ Value::Set(_), Type::Set(_))
        | (v @ Value::Tuple(_), Type::Tuple(_))
        | (v @ Value::Chan(_), Type::Chan(_)) => v,
        (v, to) => return err(pos, format!("cannot cast a {} to {to}", v.type_name())),
    };
    Ok(out)
}

fn float_to_int(x: f64, pos: Pos) -> Result<i64, RuntimeError> {
    let t = x.trunc();
    // 2^63 is exactly representable; anything at or above it does not fit.
    if !(-9_223_372_036_854_775_808.0..9_223_372_036_854_775_808.0).contains(&t) {
        return err(pos, format!("{x:?} does not fit in an int"));
    }
    Ok(t as i64)
}

fn int_to_char(n: i64, pos: Pos) -> Result<char, RuntimeError> {
    u32::try_from(n)
        .ok()
        .and_then(char::from_u32)
        .ok_or_else(|| RuntimeError {
            thrown: None,
            msg: format!("{n} is not a character"),
            pos,
        })
}

fn binary(op: BinaryOp, l: Value, r: Value, pos: Pos) -> Result<Value, RuntimeError> {
    use BinaryOp::*;
    let overflow = || RuntimeError {
        thrown: None,
        msg: "integer overflow".into(),
        pos,
    };
    match (op, &l, &r) {
        (Eq, _, _) => Ok(Value::Bool(l.equals(&r))),
        (Ne, _, _) => Ok(Value::Bool(!l.equals(&r))),
        (Add, Value::Str(a), Value::Str(b)) => Ok(Value::Str(format!("{a}{b}").into())),
        (Add, Value::List(a), Value::List(b)) => {
            let mut items = Vec::with_capacity(a.len() + b.len());
            items.extend(a.iter().cloned());
            items.extend(b.iter().cloned());
            Ok(Value::List(Arc::new(items)))
        }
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
                BitAnd => Ok(Value::Int(a & b)),
                BitOr => Ok(Value::Int(a | b)),
                BitXor => Ok(Value::Int(a ^ b)),
                Shl | Shr => {
                    let Ok(by @ 0..=63) = u32::try_from(b) else {
                        return err(pos, format!("shift by {b} is out of range (0 to 63)"));
                    };
                    Ok(Value::Int(if op == Shl { a << by } else { a >> by }))
                }
                Eq | Ne | And | Or => unreachable!("handled above"),
            }
        }
        // Floats follow IEEE 754, as C does: 1.0 / 0.0 is inf.
        (_, Value::Float(a), Value::Float(b)) => {
            let (a, b) = (*a, *b);
            match op {
                Add => Ok(Value::Float(a + b)),
                Sub => Ok(Value::Float(a - b)),
                Mul => Ok(Value::Float(a * b)),
                Div => Ok(Value::Float(a / b)),
                Lt => Ok(Value::Bool(a < b)),
                Le => Ok(Value::Bool(a <= b)),
                Gt => Ok(Value::Bool(a > b)),
                Ge => Ok(Value::Bool(a >= b)),
                _ => err(pos, format!("cannot use `{op}` on floats")),
            }
        }
        (Lt | Le | Gt | Ge, Value::Char(a), Value::Char(b)) => Ok(Value::Bool(match op {
            Lt => a < b,
            Le => a <= b,
            Gt => a > b,
            _ => a >= b,
        })),
        _ => err(
            pos,
            format!(
                "cannot use `{op}` on a {} and a {}",
                l.type_name(),
                r.type_name()
            ),
        ),
    }
}

/// A step of a place, with its index evaluated.
enum StepValue {
    Field(String),
    Index(Value),
}

/// The value a place names, ready to change. With `insert`, a last step
/// into a dict adds the key if it is missing.
fn slot_mut<'a>(
    scopes: &'a mut [Scope],
    place: &Place,
    steps: &[StepValue],
    insert: bool,
) -> Result<&'a mut Value, RuntimeError> {
    let pos = place.pos;
    let Some(mut slot) = scopes.iter_mut().rev().find_map(|s| s.get_mut(&place.name)) else {
        return err(pos, format!("undeclared variable `{}`", place.name));
    };
    for (i, step) in steps.iter().enumerate() {
        let last = i + 1 == steps.len();
        slot = match (step, slot) {
            (StepValue::Field(field), slot) => {
                let ty = slot.type_name();
                match slot.field_mut(field) {
                    Some(inner) => inner,
                    None => return err(pos, format!("a {ty} has no field `{field}`")),
                }
            }
            (StepValue::Index(index), Value::List(items)) => {
                let i = list_index(index, items.len(), pos)?;
                &mut Arc::make_mut(items)[i]
            }
            (StepValue::Index(index), Value::Dict(entries)) => {
                let entries = Arc::make_mut(entries);
                let key = Key(index.clone());
                if insert && last {
                    entries.entry(key).or_insert(Value::Nil)
                } else {
                    match entries.get_mut(&key) {
                        Some(v) => v,
                        None => return err(pos, format!("key {index:?} not found")),
                    }
                }
            }
            (StepValue::Index(_), other) => {
                return err(pos, format!("cannot index a {}", other.type_name()));
            }
        };
    }
    Ok(slot)
}

/// A list index as a position, if it is in range.
fn list_index(index: &Value, len: usize, pos: Pos) -> Result<usize, RuntimeError> {
    match index {
        Value::Int(i) if usize::try_from(*i).is_ok_and(|i| i < len) => Ok(*i as usize),
        Value::Int(i) => err(pos, format!("index {i} is out of range for length {len}")),
        other => err(
            pos,
            format!("an index must be an int, got a {}", other.type_name()),
        ),
    }
}

/// `append(xs, x)`: the list or set with `x` added.
fn append(collection: Value, item: Value, pos: Pos) -> Result<Value, RuntimeError> {
    match collection {
        Value::List(mut items) => {
            Arc::make_mut(&mut items).push(item);
            Ok(Value::List(items))
        }
        Value::Set(mut items) => {
            Arc::make_mut(&mut items).insert(Key(item));
            Ok(Value::Set(items))
        }
        other => err(
            pos,
            format!("append needs a list or a set, got a {}", other.type_name()),
        ),
    }
}
