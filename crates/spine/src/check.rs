//! The type checker. Pure: it runs before any spin starts and reports
//! every problem it finds, with positions.
//!
//! Rules checked here: known types and names, matching types everywhere
//! (Spine has no implicit conversions), struct names capitalized and
//! defined once, `main` present with no parameters and no return type,
//! and a `return` at the end of every path of every function.
//!
//! It also records each receive's element type in the tree, so the
//! interpreter can give the zero value when a channel is closed.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt;
use std::sync::Arc;

use crate::ast::*;
use crate::lexer::Pos;
use crate::native::{ArgInfo, Library, Native};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckError {
    pub msg: String,
    pub pos: Pos,
}

impl fmt::Display for CheckError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.pos, self.msg)
    }
}

/// "an int", "a bool", "an Apple": a type with its article, for messages.
fn a(ty: &Type) -> String {
    if let Type::Tuple(_) = ty {
        return format!("a tuple {ty}");
    }
    let name = ty.to_string();
    let vowel = name
        .chars()
        .next()
        .is_some_and(|c| "aeiouAEIOU".contains(c));
    format!("{} {name}", if vowel { "an" } else { "a" })
}

/// Names of the built-in functions.
pub const BUILTINS: &[&str] = &[
    "print", "sleep", "chan", "close", "len", "recv", "append", "has", "delete",
];

/// The type of an expression: a value, or nothing (a call to a function
/// with no return type).
#[derive(Debug, Clone, PartialEq)]
enum Ty {
    Void,
    Of(Type),
}

struct Sig {
    params: Vec<Type>,
    ret: Option<Type>,
}

/// Check a parsed program, filling in receive element types.
pub fn check(program: &mut Program, lib: &Library) -> Result<(), Vec<CheckError>> {
    let mut c = Checker {
        structs: HashMap::new(),
        funcs: HashMap::new(),
        natives: lib.natives.clone(),
        handles: lib.handles.iter().cloned().collect(),
        globals: HashMap::new(),
        scopes: Vec::new(),
        errors: Vec::new(),
        loops: 0,
        catches: 0,
        lambdas: RefCell::new(Vec::new()),
    };
    // The built-in `Error` struct, thrown by runtime errors and the stdlib.
    if let Some(s) = program.structs.iter().find(|s| s.name == "Error") {
        c.err(
            s.pos,
            "`Error` is a built-in struct: `struct Error { string area; string msg; }`",
        );
    }
    program.structs.retain(|s| s.name != "Error");
    // The stdlib's names are taken: always in scope, never redefined.
    for s in &program.structs {
        if lib.prelude.structs.iter().any(|p| p.name == s.name) || lib.handles.contains(&s.name) {
            let what = if lib.handles.contains(&s.name) {
                "type"
            } else {
                "struct"
            };
            c.err(s.pos, format!("`{}` is a stdlib {what}", s.name));
        }
    }
    for f in &program.functions {
        if lib.natives.contains_key(&f.name)
            || lib.prelude.functions.iter().any(|p| p.name == f.name)
        {
            c.err(f.pos, format!("`{}` is a stdlib function", f.name));
        }
    }
    // After reporting a clash, keep the stdlib's version, so the stdlib's
    // own code still checks.
    program.structs.retain(|s| {
        !lib.prelude.structs.iter().any(|p| p.name == s.name) && !lib.handles.contains(&s.name)
    });
    program.functions.retain(|f| {
        !lib.natives.contains_key(&f.name)
            && !lib.prelude.functions.iter().any(|p| p.name == f.name)
    });
    program.structs.extend(lib.prelude.structs.iter().cloned());
    program
        .functions
        .extend(lib.prelude.functions.iter().cloned());
    // Constants: the library's, then the prelude's, then the program's own,
    // each able to use the ones before it.
    let taken = lib.constant_names();
    for g in &program.globals {
        if taken.contains(&g.name) {
            c.err(g.pos, format!("`{}` is a stdlib constant", g.name));
        }
    }
    program.globals.retain(|g| !taken.contains(&g.name));
    let mut globals = lib.prelude.globals.clone();
    globals.append(&mut program.globals);
    program.globals = globals;
    program.structs.insert(0, error_struct());
    c.declare(program);
    for k in &lib.constants {
        c.globals.insert(k.name.clone(), k.ty.clone());
    }
    for g in &mut program.globals {
        c.global(g);
    }
    for f in &mut program.functions {
        c.function(f);
    }
    let mut errors = c.errors;
    errors.sort_by_key(|e| (e.pos.line, e.pos.col));
    errors.dedup();
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

struct Checker {
    structs: HashMap<String, Vec<(String, Type)>>,
    funcs: HashMap<String, Sig>,
    natives: HashMap<String, Native>,
    handles: HashSet<String>,
    /// Constants every function can read: the library's and the program's
    /// own top-level ones.
    globals: HashMap<String, Type>,
    scopes: Vec<HashMap<String, Type>>,
    errors: Vec<CheckError>,
    /// How many loops enclose the statement being checked.
    loops: usize,
    /// How many catch blocks enclose it (`throw;` needs one).
    catches: usize,
    /// The `func` literals around the code being checked, innermost last:
    /// how many scopes were open where each starts, and the outer
    /// variables it uses (its captures). A RefCell, so reading a variable
    /// can record a capture.
    lambdas: RefCell<Vec<(usize, BTreeSet<String>)>>,
}

impl Checker {
    fn err(&mut self, pos: Pos, msg: impl Into<String>) {
        self.errors.push(CheckError {
            msg: msg.into(),
            pos,
        });
    }

    /// Collect structs and function signatures, and check them.
    fn declare(&mut self, program: &Program) {
        for s in &program.structs {
            if self.structs.contains_key(&s.name) {
                self.err(s.pos, format!("struct `{}` is defined twice", s.name));
                continue;
            }
            self.structs.insert(s.name.clone(), s.fields.clone());
        }
        for s in &program.structs {
            let mut seen = HashSet::new();
            for (field, ty) in &s.fields {
                if !seen.insert(field) {
                    self.err(
                        s.pos,
                        format!("field `{field}` appears twice in `{}`", s.name),
                    );
                }
                self.known_type(ty, s.pos);
            }
            if self.contains_itself(&s.name, &s.name, &mut HashSet::new()) {
                self.err(
                    s.pos,
                    format!(
                        "struct `{}` contains itself; structs are values, so it would be infinite",
                        s.name
                    ),
                );
            }
        }
        for f in &program.functions {
            if BUILTINS.contains(&f.name.as_str()) {
                self.err(f.pos, format!("`{}` is a built-in function", f.name));
                continue;
            }
            if self.funcs.contains_key(&f.name) {
                self.err(f.pos, format!("function `{}` is defined twice", f.name));
                continue;
            }
            for p in &f.params {
                self.known_type(&p.ty, f.pos);
            }
            if let Some(ret) = &f.ret {
                self.known_type(ret, f.pos);
            }
            let sig = Sig {
                params: f.params.iter().map(|p| p.ty.clone()).collect(),
                ret: f.ret.clone(),
            };
            self.funcs.insert(f.name.clone(), sig);
        }
        match program.functions.iter().find(|f| f.name == "main") {
            None => self.err(Pos { line: 1, col: 1 }, "no `main` function"),
            Some(main) if !main.params.is_empty() || main.ret.is_some() => self.err(
                main.pos,
                "`main` takes no parameters and returns nothing: `func main() { ...; return; }`",
            ),
            Some(_) => {}
        }
    }

    fn known_type(&mut self, ty: &Type, pos: Pos) {
        match ty {
            Type::Chan(elem) | Type::List(elem) => self.known_type(elem, pos),
            Type::Set(elem) => {
                self.known_type(elem, pos);
                self.key_type(elem, ty, pos);
            }
            Type::Dict(key, value) => {
                self.known_type(key, pos);
                self.known_type(value, pos);
                self.key_type(key, ty, pos);
            }
            Type::Tuple(items) => {
                for t in items {
                    self.known_type(t, pos);
                }
            }
            Type::Func(params, ret) => {
                for t in params {
                    self.known_type(t, pos);
                }
                if let Some(t) = ret {
                    self.known_type(t, pos);
                }
            }
            Type::Optional(inner) => {
                if matches!(**inner, Type::Nil | Type::Optional(_)) {
                    self.err(
                        pos,
                        format!("`{ty}` is not a type: `?` goes after a plain type"),
                    );
                }
                self.known_type(inner, pos);
            }
            Type::Struct(name)
                if !self.structs.contains_key(name) && !self.handles.contains(name) =>
            {
                self.err(pos, format!("unknown type `{name}`"))
            }
            _ => {}
        }
    }

    /// Report a set element or dict key type that cannot be sorted.
    fn key_type(&mut self, key: &Type, whole: &Type, pos: Pos) {
        if !self.is_key(key) {
            self.err(
                pos,
                format!("`{whole}`: {} cannot be a key; keys and set elements are ints, chars, bools, strings, or tuples and structs of those", a(key)),
            );
        }
    }

    /// Whether values of this type can be dict keys or set elements: they
    /// need an order, so no floats, channels, collections or optionals.
    fn is_key(&self, ty: &Type) -> bool {
        match ty {
            Type::Int | Type::Char | Type::Bool | Type::Str => true,
            Type::Tuple(items) => items.iter().all(|t| self.is_key(t)),
            Type::Struct(name) if self.handles.contains(name) => false,
            Type::Struct(name) => self
                .structs
                .get(name)
                .is_none_or(|fields| fields.iter().all(|(_, t)| self.is_key(t))),
            _ => false,
        }
    }

    fn contains_itself(&self, target: &str, name: &str, seen: &mut HashSet<String>) -> bool {
        if !seen.insert(name.to_string()) {
            return false;
        }
        let Some(fields) = self.structs.get(name) else {
            return false;
        };
        fields
            .iter()
            .any(|(_, ty)| self.type_contains(ty, target, seen))
    }

    /// Whether a value of type `ty` holds the struct `target` inside it.
    fn type_contains(&self, ty: &Type, target: &str, seen: &mut HashSet<String>) -> bool {
        match ty {
            Type::Struct(inner) => inner == target || self.contains_itself(target, inner, seen),
            Type::Tuple(items) => items.iter().any(|t| self.type_contains(t, target, seen)),
            _ => false,
        }
    }

    /// Whether a variable of this type can start with a zero value. A
    /// channel cannot: it must be made with `chan(n)`.
    fn has_zero(&self, ty: &Type) -> bool {
        match ty {
            Type::Int | Type::Float | Type::Char | Type::Bool | Type::Str => true,
            Type::Chan(_) | Type::Func(..) => false,
            Type::Tuple(items) => items.iter().all(|t| self.has_zero(t)),
            Type::Optional(_) | Type::Nil => true,
            Type::List(_) | Type::Dict(..) | Type::Set(_) => true,
            Type::Var(_) | Type::Any => false,
            // A handle is made by a stdlib function, like a channel by `chan`.
            Type::Struct(name) if self.handles.contains(name) => false,
            // An unknown struct is reported elsewhere; don't add a second error.
            Type::Struct(name) => self
                .structs
                .get(name)
                .is_none_or(|fields| fields.iter().all(|(_, t)| self.has_zero(t))),
        }
    }

    fn lookup(&self, name: &str) -> Option<&Type> {
        self.lookup_local(name).or_else(|| self.globals.get(name))
    }

    fn lookup_local(&self, name: &str) -> Option<&Type> {
        let (i, ty) = self
            .scopes
            .iter()
            .enumerate()
            .rev()
            .find_map(|(i, s)| s.get(name).map(|t| (i, t)))?;
        // A variable from outside a `func` literal is copied into it.
        for (start, captures) in self.lambdas.borrow_mut().iter_mut() {
            if i < *start {
                captures.insert(name.to_string());
            }
        }
        Some(ty)
    }

    /// Whether `name` is a variable from outside the innermost `func`
    /// literal, which the literal only has a copy of.
    fn is_captured(&self, name: &str) -> bool {
        let Some(start) = self.lambdas.borrow().last().map(|l| l.0) else {
            return false;
        };
        self.scopes
            .iter()
            .enumerate()
            .rev()
            .find(|(_, s)| s.contains_key(name))
            .is_some_and(|(i, _)| i < start)
    }

    fn define(&mut self, name: &str, ty: Type, pos: Pos) {
        if self.globals.contains_key(name) {
            self.err(
                pos,
                format!("`{name}` is a constant for the whole program; use another name"),
            );
            return;
        }
        let scope = self.scopes.last_mut().expect("a scope");
        if scope.contains_key(name) {
            self.err(pos, format!("`{name}` is already declared in this block"));
        } else {
            scope.insert(name.to_string(), ty);
        }
    }

    /// A top-level constant: its value may use the constants before it.
    fn global(&mut self, g: &mut Global) {
        self.scopes = vec![HashMap::new()];
        self.known_type(&g.ty, g.pos);
        if self.globals.contains_key(&g.name) {
            self.err(g.pos, format!("constant `{}` is defined twice", g.name));
            return;
        }
        if matches!(g.ty, Type::Nil) {
            self.err(g.pos, "a constant cannot have the type nil");
        }
        self.expect(&mut g.value, &g.ty);
        self.globals.insert(g.name.clone(), g.ty.clone());
    }

    /// Whether `name` is a constant: written in capitals (also a local
    /// one), or a library constant such as `stdin`.
    fn is_constant(&self, name: &str) -> bool {
        is_constant_name(name)
            || (self.globals.contains_key(name) && self.lookup_local(name).is_none())
    }

    /// Report a write to a constant; `true` if it is one.
    fn constant_write(&mut self, name: &str, pos: Pos) -> bool {
        if self.is_constant(name) {
            self.err(pos, format!("`{name}` is a constant: it cannot change"));
            return true;
        }
        if self.is_captured(name) {
            self.err(
                pos,
                format!(
                    "`{name}` comes from outside this func literal, which has a copy it can only read; declare a variable of its own to change"
                ),
            );
            return true;
        }
        false
    }

    fn function(&mut self, f: &mut Function) {
        self.scopes = vec![HashMap::new()];
        self.loops = 0;
        self.catches = 0;
        for p in &f.params {
            self.define(&p.name, p.ty.clone(), f.pos);
        }
        let ret = f.ret.clone();
        self.block(&mut f.body, &ret);
        if !terminates(&f.body) {
            let msg = match &f.ret {
                Some(t) => format!(
                    "function `{}` must end with `return` ({}) on every path",
                    f.name,
                    a(t)
                ),
                None => format!(
                    "function `{}` must end with `return;` on every path",
                    f.name
                ),
            };
            self.err(f.pos, msg);
        }
    }

    /// `x != nil` or `x == nil` (either way round) on an optional local
    /// variable: its name, its plain type, and whether the test is `!=`.
    fn nil_check(&self, cond: &Expr) -> Option<(String, Type, bool)> {
        let Expr::Binary {
            op: op @ (BinaryOp::Ne | BinaryOp::Eq),
            left,
            right,
            ..
        } = cond
        else {
            return None;
        };
        let name = match (&**left, &**right) {
            (Expr::Var { name, .. }, Expr::Nil(_)) | (Expr::Nil(_), Expr::Var { name, .. }) => name,
            _ => return None,
        };
        match self.lookup(name)? {
            Type::Optional(inner) => Some((name.clone(), (**inner).clone(), *op == BinaryOp::Ne)),
            _ => None,
        }
    }

    /// A block in which `narrow` (a variable and its plain type) is known
    /// not to be nil.
    fn narrowed_block(
        &mut self,
        stmts: &mut [Stmt],
        ret: &Option<Type>,
        narrow: Option<(String, Type)>,
    ) {
        match narrow {
            Some((name, ty)) => {
                self.scopes.push(HashMap::from([(name, ty)]));
                self.block(stmts, ret);
                self.scopes.pop();
            }
            None => self.block(stmts, ret),
        }
    }

    fn loop_body(&mut self, body: &mut [Stmt], ret: &Option<Type>) {
        self.loops += 1;
        self.block(body, ret);
        self.loops -= 1;
    }

    fn block(&mut self, stmts: &mut [Stmt], ret: &Option<Type>) {
        self.scopes.push(HashMap::new());
        for stmt in stmts {
            self.stmt(stmt, ret);
            // After `if (x == nil) { ...return; }`, `x` is not nil for the
            // rest of the block.
            if let Stmt::If {
                cond,
                then,
                otherwise: None,
            } = stmt
                && terminates(then)
                && let Some((name, inner, false)) = self.nil_check(cond)
            {
                self.scopes.last_mut().expect("a scope").insert(name, inner);
            }
        }
        self.scopes.pop();
    }

    fn stmt(&mut self, stmt: &mut Stmt, ret: &Option<Type>) {
        match stmt {
            Stmt::Decl {
                ty,
                name,
                value,
                pos,
            } => {
                self.known_type(ty, *pos);
                match value {
                    Some(value) => self.expect(value, ty),
                    None if !self.has_zero(ty) => {
                        let how = match ty {
                            Type::Struct(h) if self.handles.contains(h) => {
                                format!(
                                    "a {h} comes from a stdlib function, or write `{h}?` for one that may be nil"
                                )
                            }
                            Type::Func(..) => {
                                "give it a `func` literal or a function's name".to_string()
                            }
                            _ => "make channels with `chan(n)`".to_string(),
                        };
                        self.err(
                            *pos,
                            format!(
                                "`{name}` needs a value: {} has no zero value ({how})",
                                a(ty)
                            ),
                        )
                    }
                    None => {}
                }
                self.define(name, ty.clone(), *pos);
            }
            Stmt::DeclTuple { vars, value, pos } => {
                for (ty, _) in vars.iter() {
                    self.known_type(ty, *pos);
                }
                let want = Type::Tuple(vars.iter().map(|(t, _)| t.clone()).collect());
                self.expect(value, &want);
                for (ty, name) in vars.iter() {
                    self.define(name, ty.clone(), *pos);
                }
            }
            Stmt::Assign { target, value, .. } => {
                if let Some(ty) = self.place(target) {
                    self.expect(value, &ty);
                }
            }
            Stmt::If {
                cond,
                then,
                otherwise,
            } => {
                self.expect(cond, &Type::Bool);
                // `if (x != nil)`: inside, the optional variable `x` is a
                // plain value; `if (x == nil)` does the same for `else`.
                let narrow = self.nil_check(cond);
                let (then_narrow, else_narrow) = match narrow {
                    Some((name, inner, true)) => (Some((name, inner)), None),
                    Some((name, inner, false)) => (None, Some((name, inner))),
                    None => (None, None),
                };
                self.narrowed_block(then, ret, then_narrow);
                if let Some(otherwise) = otherwise {
                    self.narrowed_block(otherwise, ret, else_narrow);
                }
            }
            Stmt::While { cond, body } => {
                self.expect(cond, &Type::Bool);
                self.loop_body(body, ret);
            }
            Stmt::For {
                init,
                cond,
                step,
                body,
            } => {
                // The loop's own scope holds a variable declared in `init`.
                self.scopes.push(HashMap::new());
                if let Some(init) = init {
                    self.stmt(init, ret);
                }
                if let Some(cond) = cond {
                    self.expect(cond, &Type::Bool);
                }
                if let Some(step) = step {
                    self.stmt(step, ret);
                }
                self.loop_body(body, ret);
                self.scopes.pop();
            }
            Stmt::ForIn {
                ty,
                name,
                iter,
                body,
                pos,
            } => {
                self.known_type(ty, *pos);
                let elem = match self.value(iter, None) {
                    Some(Type::List(t) | Type::Set(t)) => Some(*t),
                    Some(Type::Dict(k, _)) => Some(*k),
                    Some(Type::Str) => Some(Type::Char),
                    Some(Type::Chan(t)) => Some(*t),
                    Some(other) => {
                        self.err(
                            iter.pos(),
                            format!("cannot loop over {}; `for (... in ...)` takes a list, a set, a dict, a string or a channel", a(&other)),
                        );
                        None
                    }
                    None => None,
                };
                if let Some(elem) = elem
                    && elem != *ty
                {
                    self.err(
                        *pos,
                        format!("the loop variable `{name}` must be {}, the type the collection holds, not {}", a(&elem), a(ty)),
                    );
                }
                self.scopes.push(HashMap::new());
                self.define(name, ty.clone(), *pos);
                self.loop_body(body, ret);
                self.scopes.pop();
            }
            Stmt::Throw { value, ty, pos } => match value {
                Some(value) => {
                    *ty = self.value(value, None);
                }
                None if self.catches == 0 => {
                    self.err(
                        *pos,
                        "`throw;` (throw again) is only allowed inside a catch",
                    );
                }
                None => {}
            },
            Stmt::Try { body, catches, .. } => {
                self.block(body, ret);
                let mut seen: Vec<Type> = Vec::new();
                let count = catches.len();
                for (i, catch) in catches.iter_mut().enumerate() {
                    match &catch.ty {
                        None if i + 1 < count => {
                            self.err(catch.pos, "`catch (...)` must be the last catch")
                        }
                        None => {}
                        Some(t) => {
                            self.known_type(t, catch.pos);
                            if seen.contains(t) {
                                self.err(catch.pos, format!("{} is already caught above", a(t)));
                            }
                            seen.push(t.clone());
                        }
                    }
                    self.scopes.push(HashMap::new());
                    if let (Some(t), Some(name)) = (&catch.ty, &catch.name) {
                        self.define(name, t.clone(), catch.pos);
                    }
                    self.catches += 1;
                    self.block(&mut catch.body, ret);
                    self.catches -= 1;
                    self.scopes.pop();
                }
            }
            Stmt::Break { pos } if self.loops == 0 => {
                self.err(*pos, "`break` is only allowed inside a loop");
            }
            Stmt::Continue { pos } if self.loops == 0 => {
                self.err(*pos, "`continue` is only allowed inside a loop");
            }
            Stmt::Break { .. } | Stmt::Continue { .. } => {}
            Stmt::Return { value, pos } => match (value, ret) {
                (None, None) => {}
                (Some(v), Some(t)) => self.expect(v, t),
                (Some(_), None) => self.err(*pos, "this function returns nothing: use `return;`"),
                (None, Some(t)) => self.err(
                    *pos,
                    format!("this function returns {}: `return` needs a value", a(t)),
                ),
            },
            Stmt::Spin { call } => {
                if call.name == "recv" {
                    self.err(call.pos, "cannot `spin` the built-in `recv`");
                }
                self.call(call, None);
            }
            Stmt::Yield { .. } => {}
            Stmt::Send { chan, value, pos } => match self.expr(chan, None) {
                Some(Ty::Of(Type::Chan(elem))) => self.expect(value, &elem),
                Some(Ty::Of(other)) => self.err(
                    *pos,
                    format!("cannot send to {}; `<-` needs a channel", a(&other)),
                ),
                Some(Ty::Void) => self.err(*pos, "cannot send to nothing"),
                None => {}
            },
            Stmt::Expr(expr) => {
                self.expr(expr, None);
            }
            Stmt::Block(stmts) => self.block(stmts, ret),
        }
    }

    /// The type of an assignment target.
    fn place(&mut self, place: &mut Place) -> Option<Type> {
        if self.constant_write(&place.name, place.pos) {
            return None;
        }
        let Some(mut ty) = self.lookup(&place.name).cloned() else {
            self.err(place.pos, format!("undeclared variable `{}`", place.name));
            return None;
        };
        for step in &mut place.path {
            ty = match step {
                Step::Field(field) => self.field_type(&ty, field, place.pos)?,
                Step::Index(_) if ty == Type::Str => {
                    self.err(
                        place.pos,
                        "a string cannot be changed in place; build a new one",
                    );
                    return None;
                }
                Step::Index(index) => self.index_type(&ty, index, place.pos)?,
            };
        }
        Some(ty)
    }

    /// The type of `base[index]`.
    fn index_type(&mut self, base: &Type, index: &mut Expr, pos: Pos) -> Option<Type> {
        match base {
            Type::List(elem) => {
                self.expect(index, &Type::Int);
                Some((**elem).clone())
            }
            Type::Str => {
                self.expect(index, &Type::Int);
                Some(Type::Char)
            }
            Type::Dict(key, value) => {
                self.expect(index, key);
                Some((**value).clone())
            }
            Type::Optional(inner) => {
                self.err(
                    pos,
                    format!(
                        "this {base} may be nil: check it with `!= nil` first, or cast it with `({inner}) ...`"
                    ),
                );
                None
            }
            Type::Set(_) => {
                self.err(
                    pos,
                    "a set has no order, so it cannot be indexed; use `has(s, x)` or loop over it",
                );
                None
            }
            other => {
                self.err(
                    pos,
                    format!(
                        "cannot index {}; `[...]` works on lists, dicts and strings",
                        a(other)
                    ),
                );
                None
            }
        }
    }

    /// The element type of a list or set literal: from the context when it
    /// gives one, else from the first item.
    fn items_type(
        &mut self,
        items: &mut [Expr],
        want: Option<&Type>,
        kind: &str,
        pos: Pos,
    ) -> Option<Type> {
        let elem = match want {
            Some(t) => t.clone(),
            None => {
                let Some(first) = items.first_mut() else {
                    self.err(
                        pos,
                        format!("cannot tell what this {kind} holds; declare it first, as in `{kind} int xs = {};`", if kind == "list" { "[]" } else { "{}" }),
                    );
                    return None;
                };
                self.value(first, None)?
            }
        };
        let skip = usize::from(want.is_none());
        for item in items.iter_mut().skip(skip) {
            self.expect(item, &elem);
        }
        Some(elem)
    }

    fn field_type(&mut self, ty: &Type, field: &str, pos: Pos) -> Option<Type> {
        if let Type::Optional(inner) = ty {
            self.err(
                pos,
                format!(
                    "this {ty} may be nil: check it with `!= nil` first, or cast it with `({inner}) ...`"
                ),
            );
            return None;
        }
        if let Type::Tuple(items) = ty {
            let part = field.parse::<usize>().ok().and_then(|i| items.get(i));
            if part.is_none() {
                let last = items.len() - 1;
                self.err(
                    pos,
                    format!("{ty} has parts `.0` to `.{last}`, not `.{field}`"),
                );
            }
            return part.cloned();
        }
        let Type::Struct(name) = ty else {
            self.err(pos, format!("{} has no fields (`.{field}`)", a(ty)));
            return None;
        };
        if self.handles.contains(name) {
            self.err(
                pos,
                format!("a {name} is a stdlib handle with no fields (`.{field}`)"),
            );
            return None;
        }
        let found = self
            .structs
            .get(name)
            .and_then(|fields| fields.iter().find(|(f, _)| f == field))
            .map(|(_, t)| t.clone());
        if found.is_none() {
            self.err(pos, format!("struct `{name}` has no field `{field}`"));
        }
        found
    }

    /// Check `expr` where a value of type `want` is needed.
    fn expect(&mut self, expr: &mut Expr, want: &Type) {
        let pos = expr.pos();
        match self.expr(expr, Some(want)) {
            Some(Ty::Of(got)) if &got == want => {}
            // C's quiet conversions: an int where a float is wanted, a
            // char where an int is wanted.
            Some(Ty::Of(got)) if widens(&got, want) => cast_in_place(expr, want.clone()),
            // A plain value or nil where an optional one is wanted.
            Some(Ty::Of(got)) if fits_optional(&got, want) => {
                if let (Type::Optional(inner), false) = (want, got == Type::Nil)
                    && got != **inner
                {
                    cast_in_place(expr, (**inner).clone());
                }
            }
            Some(Ty::Of(Type::Nil)) => self.err(
                pos,
                format!(
                    "expected {}, found nil (only an optional type such as `{want}?` can hold nil)",
                    a(want)
                ),
            ),
            Some(Ty::Of(Type::Optional(inner))) if *inner == *want => self.err(
                pos,
                format!(
                    "this {want}? may be nil: check it with `!= nil` first, or cast it with `({want}) ...`"
                ),
            ),
            Some(Ty::Of(got)) if cast_allowed(&got, want) && is_number(want) => self.err(
                pos,
                format!(
                    "expected {}, found {} (convert it with a cast: `({want}) ...`)",
                    a(want),
                    a(&got)
                ),
            ),
            Some(Ty::Of(got)) => self.err(pos, format!("expected {}, found {}", a(want), a(&got))),
            Some(Ty::Void) => self.err(
                pos,
                format!("expected {}, but this call returns nothing", a(want)),
            ),
            None => {}
        }
    }

    /// The value type of `expr`, or `None` after reporting an error.
    fn value(&mut self, expr: &mut Expr, hint: Option<&Type>) -> Option<Type> {
        let pos = expr.pos();
        match self.expr(expr, hint)? {
            Ty::Of(t) => Some(t),
            Ty::Void => {
                self.err(pos, "this call returns nothing, so it has no value");
                None
            }
        }
    }

    /// `hint` is the type the context wants; only `chan(n)` needs it.
    fn expr(&mut self, expr: &mut Expr, hint: Option<&Type>) -> Option<Ty> {
        // `f(x)` where `f` is a variable holding a function: a call of a
        // function value.
        if let Expr::Call(call) = expr
            && matches!(self.lookup_local(&call.name), Some(Type::Func(..)))
        {
            let callee = Expr::Var {
                name: std::mem::take(&mut call.name),
                pos: call.pos,
            };
            *expr = Expr::Apply {
                callee: Box::new(callee),
                args: std::mem::take(&mut call.args),
                pos: call.pos,
            };
        }
        let ty = match expr {
            Expr::Int(..) => Type::Int,
            Expr::Float(..) => Type::Float,
            Expr::Char(..) => Type::Char,
            Expr::Str(..) => Type::Str,
            Expr::Interp(parts, _) => {
                for part in parts {
                    let InterpExpr::Hole {
                        expr,
                        width,
                        format,
                    } = part
                    else {
                        continue;
                    };
                    let pos = expr.pos();
                    let Some(ty) = self.value(expr, None) else {
                        continue;
                    };
                    let Some((written, _)) = format else {
                        continue;
                    };
                    // The parser has already checked the format itself.
                    let Ok((_, kind)) = crate::format::hole_format(written, *width) else {
                        continue;
                    };
                    let ok = match kind {
                        crate::format::Kind::Int => ty == Type::Int,
                        _ => matches!(ty, Type::Float | Type::Int),
                    };
                    if !ok {
                        let need = match kind {
                            crate::format::Kind::Int => "an int",
                            _ => "a number",
                        };
                        let msg = format!(
                            "the format `{written}` needs {need}, found {}",
                            crate::format::article(&ty)
                        );
                        self.err(pos, msg);
                    }
                }
                Type::Str
            }
            Expr::Bool(..) => Type::Bool,
            Expr::Nil(_) => Type::Nil,
            Expr::Var { name, pos } => match self.lookup(name) {
                Some(t) => t.clone(),
                // A named function used as a value.
                None if self.funcs.contains_key(name.as_str()) => {
                    let sig = &self.funcs[name.as_str()];
                    Type::Func(sig.params.clone(), sig.ret.clone().map(Box::new))
                }
                None if self.natives.contains_key(name.as_str())
                    || BUILTINS.contains(&name.as_str()) =>
                {
                    let msg = format!(
                        "the stdlib function `{name}` cannot be used as a value; wrap it in a func literal, as in `func (x float) float {{ return sqrt(x); }}`"
                    );
                    self.err(*pos, msg);
                    return None;
                }
                None => {
                    let msg = format!("undeclared variable `{name}`");
                    self.err(*pos, msg);
                    return None;
                }
            },
            Expr::Call(call) => return self.call(call, hint),
            Expr::Lambda(l) => return self.lambda(l).map(Ty::Of),
            Expr::Apply { callee, args, pos } => {
                let pos = *pos;
                let ft = self.value(callee, None)?;
                let Type::Func(params, ret) = ft else {
                    self.err(
                        pos,
                        format!("cannot call {}; only functions can be called", a(&ft)),
                    );
                    return None;
                };
                return self.apply(&params, &ret, args, pos);
            }
            Expr::Field { expr, field, pos } => {
                let base = self.value(expr, None)?;
                self.field_type(&base, field, *pos)?
            }
            Expr::StructLit { name, fields, pos } => {
                if self.handles.contains(name) {
                    self.err(
                        *pos,
                        format!("`{name}` is a stdlib handle: only stdlib functions make one"),
                    );
                    return None;
                }
                let Some(def) = self.structs.get(name).cloned() else {
                    self.err(*pos, format!("unknown struct `{name}`"));
                    return None;
                };
                let mut given = HashSet::new();
                for (field, value) in fields.iter_mut() {
                    if !given.insert(field.clone()) {
                        self.err(*pos, format!("field `{field}` is given twice"));
                    }
                    match def.iter().find(|(f, _)| f == field) {
                        Some((_, t)) => self.expect(value, t),
                        None => self.err(*pos, format!("struct `{name}` has no field `{field}`")),
                    }
                }
                for (field, t) in &def {
                    if !given.contains(field) && !self.has_zero(t) {
                        self.err(*pos, format!("field `{field}` ({t}) needs a value"));
                    }
                }
                Type::Struct(name.clone())
            }
            Expr::Unary { op, expr, pos } => {
                let pos = *pos;
                match op {
                    UnaryOp::Not => {
                        self.expect(expr, &Type::Bool);
                        Type::Bool
                    }
                    UnaryOp::Neg => {
                        let t = self.number(expr)?;
                        if t == Type::Float {
                            Type::Float
                        } else {
                            Type::Int
                        }
                    }
                    UnaryOp::BitNot => self.int_operand(expr, "~", pos)?,
                }
            }
            Expr::Tuple { items, .. } => match hint {
                // With a known tuple type each part is checked against
                // its own type, so `(1, 2)` can fill an `(int, float)`.
                Some(Type::Tuple(want)) if want.len() == items.len() => {
                    for (item, t) in items.iter_mut().zip(want) {
                        self.expect(item, t);
                    }
                    Type::Tuple(want.clone())
                }
                _ => {
                    let mut types = Vec::new();
                    for item in items.iter_mut() {
                        types.push(self.value(item, None)?);
                    }
                    Type::Tuple(types)
                }
            },
            Expr::List { items, pos } => {
                let want = match hint.map(plain) {
                    Some(Type::List(t)) => Some(&**t),
                    _ => None,
                };
                Type::List(Box::new(self.items_type(items, want, "list", *pos)?))
            }
            Expr::Set { items, pos } => {
                let want = match hint.map(plain) {
                    Some(Type::Set(t)) => Some(&**t),
                    _ => None,
                };
                let elem = self.items_type(items, want, "set", *pos)?;
                if want.is_none() && !self.is_key(&elem) {
                    self.err(*pos, format!("{} cannot be a set element; set elements are ints, chars, bools, strings, or tuples and structs of those", a(&elem)));
                }
                Type::Set(Box::new(elem))
            }
            Expr::Dict { entries, pos } => match hint.map(plain) {
                // `{}` where a set is wanted is the empty set.
                Some(t @ Type::Set(_)) if entries.is_empty() => {
                    let t = t.clone();
                    *expr = Expr::Set {
                        items: Vec::new(),
                        pos: *pos,
                    };
                    t
                }
                Some(Type::Dict(key, value)) => {
                    let (key, value) = ((**key).clone(), (**value).clone());
                    for (k, v) in entries.iter_mut() {
                        self.expect(k, &key);
                        self.expect(v, &value);
                    }
                    Type::Dict(Box::new(key), Box::new(value))
                }
                _ => {
                    let Some((k0, v0)) = entries.first_mut() else {
                        self.err(*pos, "cannot tell what this dict holds; declare it first, as in `dict string int d = {};`");
                        return None;
                    };
                    let key = self.value(k0, None)?;
                    let value = self.value(v0, None)?;
                    for (k, v) in entries.iter_mut().skip(1) {
                        self.expect(k, &key);
                        self.expect(v, &value);
                    }
                    if !self.is_key(&key) {
                        self.err(*pos, format!("{} cannot be a dict key; keys are ints, chars, bools, strings, or tuples and structs of those", a(&key)));
                    }
                    Type::Dict(Box::new(key), Box::new(value))
                }
            },
            Expr::Index {
                expr: base,
                index,
                zero,
                pos,
            } => {
                let base_ty = self.value(base, None)?;
                let t = self.index_type(&base_ty, index, *pos)?;
                if matches!(base_ty, Type::Dict(..)) && self.has_zero(&t) {
                    *zero = Some(t.clone());
                }
                t
            }
            Expr::AddrOf { pos, .. } => {
                self.err(
                    *pos,
                    "`&` only goes before a variable that a function such as `scanf` stores into",
                );
                return None;
            }
            Expr::Cast { to, expr, pos } => {
                let from = self.value(expr, None)?;
                if !cast_allowed(&from, to) {
                    self.err(*pos, format!("cannot cast {} to {}", a(&from), a(to)));
                    return None;
                }
                to.clone()
            }
            Expr::Recv { chan, elem, pos } => match self.value(chan, None)? {
                Type::Chan(t) => {
                    *elem = Some((*t).clone());
                    *t
                }
                other => {
                    self.err(
                        *pos,
                        format!("cannot receive from {}; `<-` needs a channel", a(&other)),
                    );
                    return None;
                }
            },
            Expr::Binary {
                op,
                left,
                right,
                pos,
            } => {
                let pos = *pos;
                match op {
                    BinaryOp::And | BinaryOp::Or => {
                        self.expect(left, &Type::Bool);
                        self.expect(right, &Type::Bool);
                        Type::Bool
                    }
                    BinaryOp::Eq | BinaryOp::Ne => {
                        let l = self.value(left, None)?;
                        let r = self.value(right, Some(&l))?;
                        if matches!(l, Type::Func(..)) || matches!(r, Type::Func(..)) {
                            self.err(pos, "functions cannot be compared with `==` or `!=`");
                            return None;
                        }
                        if l != r {
                            if is_number(&l) && is_number(&r) {
                                self.promote(left, &l, right, &r);
                            } else if fits_optional(&r, &l) || fits_optional(&l, &r) {
                                // `x == nil`, `x != 5` with an optional `x`;
                                // `x == 1` with a `float?` compares 1.0.
                                if let Type::Optional(inner) = &l
                                    && widens(&r, inner)
                                {
                                    cast_in_place(right, (**inner).clone());
                                }
                                if let Type::Optional(inner) = &r
                                    && widens(&l, inner)
                                {
                                    cast_in_place(left, (**inner).clone());
                                }
                            } else {
                                self.err(pos, format!("cannot compare {} with {}", a(&l), a(&r)));
                            }
                        }
                        Type::Bool
                    }
                    BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge => {
                        let l = self.value(left, None)?;
                        let r = self.value(right, None)?;
                        // Two chars compare as chars; other numbers as numbers.
                        if !(l == Type::Char && r == Type::Char) {
                            self.arith(left, l, right, r, *op, pos)?;
                        }
                        Type::Bool
                    }
                    BinaryOp::Add => {
                        let l = self.value(left, None)?;
                        if l == Type::Str || matches!(l, Type::List(_)) {
                            self.expect(right, &l);
                            l
                        } else {
                            let r = self.value(right, None)?;
                            self.arith(left, l, right, r, *op, pos)?
                        }
                    }
                    BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div => {
                        let l = self.value(left, None)?;
                        let r = self.value(right, None)?;
                        self.arith(left, l, right, r, *op, pos)?
                    }
                    BinaryOp::Rem
                    | BinaryOp::BitAnd
                    | BinaryOp::BitOr
                    | BinaryOp::BitXor
                    | BinaryOp::Shl
                    | BinaryOp::Shr => {
                        let name = op.to_string();
                        let l = self.int_operand(left, &name, pos);
                        let r = self.int_operand(right, &name, pos);
                        l?;
                        r?;
                        Type::Int
                    }
                }
            }
        };
        Some(Ty::Of(ty))
    }

    /// The type of an operand that must be a number (`int`, `float` or
    /// `char`); a char is used as an int.
    fn number(&mut self, expr: &mut Expr) -> Option<Type> {
        let pos = expr.pos();
        let t = self.value(expr, None)?;
        match t {
            Type::Int | Type::Float => Some(t),
            Type::Char => {
                cast_in_place(expr, Type::Int);
                Some(Type::Int)
            }
            other => {
                self.err(pos, format!("expected a number, found {}", a(&other)));
                None
            }
        }
    }

    /// An operand of `%`, `~`, `&`, `|`, `^`, `<<` or `>>`: an int, or a
    /// char used as an int.
    fn int_operand(&mut self, expr: &mut Expr, op: &str, pos: Pos) -> Option<Type> {
        let t = self.value(expr, None)?;
        match t {
            Type::Int => Some(Type::Int),
            Type::Char => {
                cast_in_place(expr, Type::Int);
                Some(Type::Int)
            }
            other => {
                self.err(pos, format!("`{op}` needs ints, found {}", a(&other)));
                None
            }
        }
    }

    /// Arithmetic on two numbers, as in C: chars count as ints, and an int
    /// next to a float becomes a float. Returns the result type.
    fn arith(
        &mut self,
        left: &mut Expr,
        l: Type,
        right: &mut Expr,
        r: Type,
        op: BinaryOp,
        pos: Pos,
    ) -> Option<Type> {
        for t in [&l, &r] {
            if !is_number(t) {
                self.err(pos, format!("`{op}` needs numbers, found {}", a(t)));
                return None;
            }
        }
        Some(self.promote(left, &l, right, &r))
    }

    /// Bring two numbers to one type: float if either is a float, else int.
    fn promote(&mut self, left: &mut Expr, l: &Type, right: &mut Expr, r: &Type) -> Type {
        let to = if *l == Type::Float || *r == Type::Float {
            Type::Float
        } else {
            Type::Int
        };
        if *l != to {
            cast_in_place(left, to.clone());
        }
        if *r != to {
            cast_in_place(right, to.clone());
        }
        to
    }

    /// A call to a stdlib function: match the arguments against its
    /// signature, binding type variables such as `T` from the arguments.
    /// The arguments of a call of a function value.
    fn apply(
        &mut self,
        params: &[Type],
        ret: &Option<Box<Type>>,
        args: &mut [Expr],
        pos: Pos,
    ) -> Option<Ty> {
        if args.len() != params.len() {
            self.err(
                pos,
                format!(
                    "this function takes {} argument{}, but {} {} given",
                    params.len(),
                    if params.len() == 1 { "" } else { "s" },
                    args.len(),
                    if args.len() == 1 { "was" } else { "were" }
                ),
            );
        } else {
            for (arg, want) in args.iter_mut().zip(params) {
                self.expect(arg, want);
            }
        }
        Some(ret.as_ref().map_or(Ty::Void, |t| Ty::Of((**t).clone())))
    }

    /// A `func` literal: its body is checked like a function's, and every
    /// variable it uses from outside becomes a capture.
    fn lambda(&mut self, l: &mut Lambda) -> Option<Type> {
        for p in &l.params {
            self.known_type(&p.ty, l.pos);
        }
        if let Some(t) = &l.ret {
            self.known_type(t, l.pos);
        }
        // `break`, `continue` and `throw;` do not reach out of the literal.
        let (loops, catches) = (self.loops, self.catches);
        self.loops = 0;
        self.catches = 0;
        let start = self.scopes.len();
        self.lambdas.borrow_mut().push((start, BTreeSet::new()));
        self.scopes.push(HashMap::new());
        for p in &l.params {
            self.define(&p.name, p.ty.clone(), l.pos);
        }
        let ret = l.ret.clone();
        let body = Arc::make_mut(&mut l.body);
        self.block(body, &ret);
        if !terminates(body) {
            let msg = match &ret {
                Some(t) => format!(
                    "a func literal must end with `return` ({}) on every path",
                    a(t)
                ),
                None => "a func literal must end with `return;` on every path".to_string(),
            };
            self.err(l.pos, msg);
        }
        self.scopes.truncate(start);
        let (_, captures) = self.lambdas.borrow_mut().pop().expect("pushed above");
        l.captures = captures.into_iter().collect();
        (self.loops, self.catches) = (loops, catches);
        Some(Type::Func(
            l.params.iter().map(|p| p.ty.clone()).collect(),
            l.ret.clone().map(Box::new),
        ))
    }

    fn native_call(&mut self, call: &mut Call, hint: Option<&Type>) -> Option<Ty> {
        let native = self.natives[&call.name].clone();
        let sig = &native.sig;
        let n = sig.params.len();
        let count_ok = if sig.variadic.is_some() {
            call.args.len() >= n
        } else {
            call.args.len() == n
        };
        if !count_ok {
            let least = if sig.variadic.is_some() {
                "at least "
            } else {
                ""
            };
            let msg = format!(
                "`{}` takes {least}{n} argument(s), got {}",
                call.name,
                call.args.len()
            );
            self.err(call.pos, msg);
            return None;
        }
        let mut binds = HashMap::new();
        let mut types = Vec::new();
        for (i, arg) in call.args.iter_mut().enumerate() {
            let param = sig.params.get(i).or(sig.variadic.as_ref())?;
            // `scanf("%d", &n)`: the function stores into `n`, so `n` must
            // be assignable. `&` is optional, so C lines paste unchanged.
            let stores = if i < n {
                sig.out_params.get(i).copied().unwrap_or(false)
            } else {
                sig.variadic_out
            };
            if stores {
                if let Expr::AddrOf { expr, .. } = arg {
                    let inner = std::mem::replace(&mut **expr, Expr::Nil(Pos::default()));
                    *arg = inner;
                }
                let Some(target) = as_place(arg) else {
                    self.err(
                        arg.pos(),
                        format!(
                            "`{}` changes this argument, so it must be a variable, a field or an element",
                            call.name
                        ),
                    );
                    return None;
                };
                if self.constant_write(&target.name, target.pos) {
                    return None;
                }
            }
            let literal = match arg {
                Expr::Str(text, _) => Some(text.to_string()),
                _ => None,
            };
            let want = subst(param, &binds);
            if !has_vars(&want) {
                self.expect(arg, &want);
                types.push(ArgInfo { ty: want, literal });
                continue;
            }
            let pos = arg.pos();
            let got = self.value(arg, None)?;
            if !unify(&want, &got, &mut binds) {
                self.err(
                    pos,
                    format!("`{}` needs {} here, found {}", call.name, a(&want), a(&got)),
                );
                return None;
            }
            types.push(ArgInfo { ty: got, literal });
        }
        if let Some(check) = native.check
            && let Err(msg) = check(&types)
        {
            self.err(call.pos, msg);
            return None;
        }
        let mut ret = sig.ret.as_ref().map(|ret| subst(ret, &binds));
        // A result type that no argument fixes, such as `T` in
        // `json_decode(s string) T`, comes from where the value goes:
        // `Person p = json_decode(s);`.
        if let Some(r) = &ret
            && has_vars(r)
        {
            match hint {
                Some(want) if !has_vars(want) && unify(r, want, &mut binds) => {
                    ret = Some(subst(r, &binds));
                }
                _ => {
                    self.err(
                        call.pos,
                        format!(
                            "`{}` needs to know the type it returns: use it where a type is given, as in `Person p = {}(...);`",
                            call.name, call.name
                        ),
                    );
                    return None;
                }
            }
        }
        call.ret = ret.clone();
        Some(ret.map_or(Ty::Void, Ty::Of))
    }

    fn arity(&mut self, call: &Call, n: usize) -> bool {
        if call.args.len() == n {
            return true;
        }
        let msg = format!(
            "`{}` takes {n} argument(s), got {}",
            call.name,
            call.args.len()
        );
        self.err(call.pos, msg);
        false
    }

    fn call(&mut self, call: &mut Call, hint: Option<&Type>) -> Option<Ty> {
        // `spin f(x)` with `f` a variable holding a function.
        if let Some(Type::Func(params, ret)) = self.lookup_local(&call.name).cloned() {
            return self.apply(&params, &ret, &mut call.args, call.pos);
        }
        match call.name.as_str() {
            "print" => {
                for arg in &mut call.args {
                    self.value(arg, None);
                }
                Some(Ty::Void)
            }
            "sleep" => {
                if self.arity(call, 1) {
                    self.expect(&mut call.args[0], &Type::Int);
                }
                Some(Ty::Void)
            }
            "chan" => {
                if self.arity(call, 1) {
                    self.expect(&mut call.args[0], &Type::Int);
                }
                match hint {
                    Some(t @ Type::Chan(_)) => Some(Ty::Of(t.clone())),
                    _ => {
                        self.err(call.pos, "cannot tell what this channel carries; declare it first, as in `chan int c = chan(0);`");
                        None
                    }
                }
            }
            "close" => {
                if self.arity(call, 1) {
                    match self.value(&mut call.args[0], None) {
                        Some(Type::Chan(_)) | None => {}
                        Some(other) => self.err(
                            call.pos,
                            format!("`close` needs a channel, found {}", a(&other)),
                        ),
                    }
                }
                Some(Ty::Void)
            }
            "len" => {
                if self.arity(call, 1) {
                    match self.value(&mut call.args[0], None) {
                        Some(
                            Type::Str | Type::Chan(_) | Type::List(_) | Type::Dict(..) | Type::Set(_),
                        )
                        | None => {}
                        Some(other) => self.err(
                            call.pos,
                            format!(
                                "`len` needs a string, a list, a dict, a set or a channel, found {}",
                                a(&other)
                            ),
                        ),
                    }
                }
                Some(Ty::Of(Type::Int))
            }
            "recv" => {
                // `recv(c, v)`: receive into variable `v`; false when closed.
                if self.arity(call, 2) {
                    let elem = match self.value(&mut call.args[0], None) {
                        Some(Type::Chan(t)) => Some(*t),
                        Some(other) => {
                            self.err(
                                call.pos,
                                format!("`recv` needs a channel, found {}", a(&other)),
                            );
                            None
                        }
                        None => None,
                    };
                    let target = as_place(&call.args[1]);
                    let is_place = target.is_some();
                    if let Some(t) = &target
                        && self.constant_write(&t.name, t.pos)
                    {
                        return Some(Ty::Of(Type::Bool));
                    }
                    if !is_place {
                        self.err(
                            call.args[1].pos(),
                            "the second argument of `recv` must be a variable or field",
                        );
                    } else if let Some(elem) = elem {
                        self.expect(&mut call.args[1], &elem);
                    }
                }
                Some(Ty::Of(Type::Bool))
            }
            "append" => {
                // `xs = append(xs, x)`: a new list (or set) with `x` added.
                if !self.arity(call, 2) {
                    return None;
                }
                let t = self.value(&mut call.args[0], hint)?;
                match &t {
                    Type::List(elem) | Type::Set(elem) => {
                        let elem = (**elem).clone();
                        self.expect(&mut call.args[1], &elem);
                    }
                    other => {
                        self.err(
                            call.pos,
                            format!("`append` needs a list or a set, found {}", a(other)),
                        );
                        return None;
                    }
                }
                Some(Ty::Of(t))
            }
            "has" => {
                // `has(xs, x)`: whether a list or set holds `x`, a dict has
                // the key `x`, or a string contains the string `x`.
                if self.arity(call, 2) {
                    match self.value(&mut call.args[0], None) {
                        Some(Type::List(t) | Type::Set(t) | Type::Dict(t, _)) => {
                            self.expect(&mut call.args[1], &t)
                        }
                        Some(Type::Str) => self.expect(&mut call.args[1], &Type::Str),
                        Some(other) => self.err(
                            call.pos,
                            format!(
                                "`has` needs a list, a set, a dict or a string, found {}",
                                a(&other)
                            ),
                        ),
                        None => {}
                    }
                }
                Some(Ty::Of(Type::Bool))
            }
            "delete" => {
                // `delete(d, k)`: remove a dict key, a set element, or a
                // list element by its index, in place.
                if self.arity(call, 2) {
                    let Some(mut place) = as_place(&call.args[0]) else {
                        self.err(
                            call.args[0].pos(),
                            "the first argument of `delete` must be a variable, a field or an element",
                        );
                        return Some(Ty::Void);
                    };
                    let want = match self.place(&mut place) {
                        Some(Type::Dict(k, _) | Type::Set(k)) => Some(*k),
                        Some(Type::List(_)) => Some(Type::Int),
                        Some(other) => {
                            self.err(
                                call.pos,
                                format!(
                                    "`delete` needs a dict, a set or a list, found {}",
                                    a(&other)
                                ),
                            );
                            None
                        }
                        None => None,
                    };
                    if let Some(want) = want {
                        self.expect(&mut call.args[1], &want);
                    }
                    // Keep any casts the checker put in the place's indexes.
                    self.value(&mut call.args[0], None);
                }
                Some(Ty::Void)
            }
            name if !self.funcs.contains_key(name) && self.natives.contains_key(name) => {
                self.native_call(call, hint)
            }
            name => {
                let Some(sig) = self.funcs.get(name) else {
                    let msg = format!("unknown function `{name}`");
                    self.err(call.pos, msg);
                    return None;
                };
                let (params, ret) = (sig.params.clone(), sig.ret.clone());
                if self.arity(call, params.len()) {
                    for (arg, want) in call.args.iter_mut().zip(&params) {
                        self.expect(arg, want);
                    }
                }
                Some(ret.map_or(Ty::Void, Ty::Of))
            }
        }
    }
}

/// Whether a signature type still holds a variable or `any`.
fn has_vars(t: &Type) -> bool {
    match t {
        Type::Var(_) | Type::Any => true,
        Type::Chan(t) | Type::List(t) | Type::Set(t) | Type::Optional(t) => has_vars(t),
        Type::Dict(k, v) => has_vars(k) || has_vars(v),
        Type::Tuple(items) => items.iter().any(has_vars),
        Type::Func(params, ret) => {
            params.iter().any(has_vars) || ret.as_deref().is_some_and(has_vars)
        }
        _ => false,
    }
}

/// A signature type with its bound variables filled in.
fn subst(t: &Type, binds: &HashMap<String, Type>) -> Type {
    let boxed = |t: &Type| Box::new(subst(t, binds));
    match t {
        Type::Var(v) => binds.get(v).cloned().unwrap_or_else(|| t.clone()),
        Type::Chan(t) => Type::Chan(boxed(t)),
        Type::List(t) => Type::List(boxed(t)),
        Type::Set(t) => Type::Set(boxed(t)),
        Type::Optional(t) => Type::Optional(boxed(t)),
        Type::Dict(k, v) => Type::Dict(boxed(k), boxed(v)),
        Type::Tuple(items) => Type::Tuple(items.iter().map(|t| subst(t, binds)).collect()),
        Type::Func(params, ret) => Type::Func(
            params.iter().map(|t| subst(t, binds)).collect(),
            ret.as_deref().map(boxed),
        ),
        other => other.clone(),
    }
}

/// Match a signature type against an argument's type, binding variables.
fn unify(want: &Type, got: &Type, binds: &mut HashMap<String, Type>) -> bool {
    match (want, got) {
        (Type::Any, _) => true,
        (Type::Var(v), _) => match binds.get(v) {
            Some(bound) => bound == got,
            None => {
                binds.insert(v.clone(), got.clone());
                true
            }
        },
        (Type::Chan(w), Type::Chan(g))
        | (Type::List(w), Type::List(g))
        | (Type::Set(w), Type::Set(g))
        | (Type::Optional(w), Type::Optional(g)) => unify(w, g, binds),
        (Type::Dict(wk, wv), Type::Dict(gk, gv)) => unify(wk, gk, binds) && unify(wv, gv, binds),
        (Type::Tuple(w), Type::Tuple(g)) => {
            w.len() == g.len() && w.iter().zip(g).all(|(w, g)| unify(w, g, binds))
        }
        (Type::Func(wp, wr), Type::Func(gp, gr)) => {
            wp.len() == gp.len()
                && wp.iter().zip(gp).all(|(w, g)| unify(w, g, binds))
                && match (wr, gr) {
                    (None, None) => true,
                    (Some(w), Some(g)) => unify(w, g, binds),
                    _ => false,
                }
        }
        _ => want == got,
    }
}

/// An optional type's plain type; any other type as it is.
fn plain(t: &Type) -> &Type {
    match t {
        Type::Optional(inner) => inner,
        other => other,
    }
}

fn is_number(t: &Type) -> bool {
    matches!(t, Type::Int | Type::Float | Type::Char)
}

/// Conversions C makes without a cast.
fn widens(from: &Type, to: &Type) -> bool {
    matches!(
        (from, to),
        (Type::Int, Type::Float) | (Type::Char, Type::Int) | (Type::Char, Type::Float)
    )
}

/// Whether a value of type `got` can be stored in the optional type
/// `want`: nil, or a plain value (with C's quiet conversions).
fn fits_optional(got: &Type, want: &Type) -> bool {
    let Type::Optional(inner) = want else {
        return false;
    };
    *got == Type::Nil || got == &**inner || widens(got, inner)
}

/// The built-in `struct Error { string area; string msg; }`.
pub fn error_struct() -> StructDef {
    StructDef {
        name: "Error".into(),
        fields: vec![("area".into(), Type::Str), ("msg".into(), Type::Str)],
        pos: Pos { line: 0, col: 0 },
    }
}

/// Casts `(T) x` that Spine allows: between numbers, a bool to an int,
/// any simple value to a string, and an optional value to its plain type
/// (which throws if it is nil).
fn cast_allowed(from: &Type, to: &Type) -> bool {
    if let Type::Optional(inner) = from {
        return cast_allowed(inner, to);
    }
    if let Type::Optional(inner) = to {
        return cast_allowed(from, inner);
    }
    from == to
        || (is_number(from) && is_number(to))
        || (*from == Type::Bool && *to == Type::Int)
        || (*to == Type::Str && (is_number(from) || *from == Type::Bool))
}

/// Wrap `expr` in a cast to `to`, in place.
fn cast_in_place(expr: &mut Expr, to: Type) {
    let pos = expr.pos();
    let inner = std::mem::replace(expr, Expr::Bool(false, pos));
    *expr = Expr::Cast {
        to,
        expr: Box::new(inner),
        pos,
    };
}

/// Go's "terminating statement": the last statement returns (or throws)
/// on every path.
fn terminates(stmts: &[Stmt]) -> bool {
    match stmts.last() {
        Some(Stmt::Return { .. } | Stmt::Throw { .. }) => true,
        Some(Stmt::Try { body, catches, .. }) => {
            terminates(body) && catches.iter().all(|c| terminates(&c.body))
        }
        Some(Stmt::Block(inner)) => terminates(inner),
        Some(Stmt::If {
            then,
            otherwise: Some(otherwise),
            ..
        }) => terminates(then) && terminates(otherwise),
        // A loop that never ends on its own only ends through `return`,
        // unless a `break` leaves it.
        Some(Stmt::While {
            cond: Expr::Bool(true, _),
            body,
        }) => !breaks(body),
        Some(Stmt::For {
            cond: None | Some(Expr::Bool(true, _)),
            body,
            ..
        }) => !breaks(body),
        _ => false,
    }
}

/// Whether a `break` in `stmts` leaves the loop these statements belong to
/// (a `break` inside a nested loop leaves only that loop).
fn breaks(stmts: &[Stmt]) -> bool {
    stmts.iter().any(|stmt| match stmt {
        Stmt::Break { .. } => true,
        Stmt::Block(inner) => breaks(inner),
        Stmt::If {
            then, otherwise, ..
        } => breaks(then) || otherwise.as_deref().is_some_and(breaks),
        Stmt::Try { body, catches, .. } => breaks(body) || catches.iter().any(|c| breaks(&c.body)),
        _ => false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse;

    fn errors(src: &str) -> Vec<String> {
        let mut program = parse(src).unwrap();
        check(&mut program, &Library::new())
            .err()
            .unwrap_or_default()
            .into_iter()
            .map(|e| e.msg)
            .collect()
    }

    #[test]
    fn function_values_and_closures() {
        let ok = r#"
func square(x int) int { return x * x; }
func twice(f func(int) int, x int) int { return f(f(x)); }
func main() {
    int k = 3;
    func(int) int times = func (x int) int { return x * k; };
    print(twice(times, 2), twice(square, 3));
    list func(int) int fs = [square, times];
    print(fs[0](4));
    func() hello = func () { int local = k; local = local + 1; print(local); return; };
    hello();
    spin hello();
    return;
}
"#;
        assert_eq!(errors(ok), Vec::<String>::new());
        let cases = [
            (
                "int k = 1; func() f = func () { k = 2; return; };",
                "`k` comes from outside this func literal, which has a copy it can only read; declare a variable of its own to change",
            ),
            (
                "func(int) int f = func (x int) int { return x; }; print(f == f);",
                "functions cannot be compared with `==` or `!=`",
            ),
            (
                "func(int) int f = func (x int) int { return x; }; f(1, 2);",
                "this function takes 1 argument, but 2 were given",
            ),
            (
                "func(int) int f;",
                "`f` needs a value: a func(int) int has no zero value (give it a `func` literal or a function's name)",
            ),
            (
                "func(int) int f = func (x int) int { print(x); };",
                "a func literal must end with `return` (an int) on every path",
            ),
            (
                "func(int) int f = func (x string) int { return 1; };",
                "expected a func(int) int, found a func(string) int",
            ),
            ("int n = 1; n(2);", "unknown function `n`"),
        ];
        for (body, want) in cases {
            let src = format!("func main() {{\n{body}\nreturn;\n}}\n");
            assert_eq!(errors(&src), vec![want.to_string()], "{body}");
        }
    }

    #[test]
    fn a_good_program_passes() {
        let src = r#"
            struct Point { int x; int y; }
            func add(a int, b int) int { return a + b; }
            func show(p Point, c chan Point) { c <- p; return; }
            func main() {
                chan Point c = chan(1);
                Point p = Point{x: add(1, 2)};
                p.y = 4;
                spin show(p, c);
                Point q;
                bool ok = recv(c, q);
                print(q.x == 3 && ok, len("hi"));
                return;
            }"#;
        assert_eq!(errors(src), Vec::<String>::new());
    }

    #[test]
    fn returns_are_mandatory_on_every_path() {
        assert_eq!(
            errors("func main() { }"),
            ["function `main` must end with `return;` on every path"]
        );
        let src = "func f(a int) int { if (a > 0) { return 1; } } func main() { return; }";
        assert_eq!(
            errors(src),
            ["function `f` must end with `return` (an int) on every path"]
        );
        let ok = "func f(a int) int { if (a > 0) { return 1; } else { return 2; } } func main() { return; }";
        assert_eq!(errors(ok), Vec::<String>::new());
        let ok = "func f() int { while (true) { yield; } } func main() { return; }";
        assert_eq!(errors(ok), Vec::<String>::new());
    }

    #[test]
    fn types_must_match() {
        assert_eq!(
            errors("func main() { int x = \"a\"; return; }"),
            ["expected an int, found a string"]
        );
        assert_eq!(
            errors("func main() { bool b = 1 == \"a\"; return; }"),
            ["cannot compare an int with a string"]
        );
        assert_eq!(
            errors("func main() { if (1) { } return; }"),
            ["expected a bool, found an int"]
        );
        let src = "func f() { return; } func main() { int x = f(); return; }";
        assert_eq!(
            errors(src),
            ["expected an int, but this call returns nothing"]
        );
    }

    #[test]
    fn channels_need_a_declared_type_and_a_value() {
        assert_eq!(
            errors("func main() { print(chan(0)); return; }"),
            [
                "cannot tell what this channel carries; declare it first, as in `chan int c = chan(0);`"
            ]
        );
        assert_eq!(
            errors("func main() { chan int c; return; }"),
            ["`c` needs a value: a chan int has no zero value (make channels with `chan(n)`)"]
        );
        assert_eq!(
            errors("func main() { chan int c = chan(0); c <- \"x\"; return; }"),
            ["expected an int, found a string"]
        );
    }

    #[test]
    fn structs_are_checked() {
        assert_eq!(
            errors("struct A { B b; } struct B { A a; } func main() { return; }"),
            [
                "struct `A` contains itself; structs are values, so it would be infinite",
                "struct `B` contains itself; structs are values, so it would be infinite"
            ]
        );
        let src = "struct P { int x; } func main() { P p = P{y: 1}; p.z = 2; return; }";
        assert_eq!(
            errors(src),
            ["struct `P` has no field `y`", "struct `P` has no field `z`"]
        );
        assert_eq!(errors("func main() { Q q; return; }"), ["unknown type `Q`"]);
    }

    #[test]
    fn names_calls_and_main() {
        assert_eq!(errors("func f() { return; }"), ["no `main` function"]);
        assert_eq!(
            errors("func main() { g(); return; }"),
            ["unknown function `g`"]
        );
        assert_eq!(
            errors("func main() { int x = 1; int x = 2; return; }"),
            ["`x` is already declared in this block"]
        );
        assert_eq!(
            errors("func main(a int) { return; }"),
            ["`main` takes no parameters and returns nothing: `func main() { ...; return; }`"]
        );
        assert_eq!(
            errors("func print() { return; } func main() { return; }"),
            ["`print` is a built-in function"]
        );
    }

    #[test]
    fn receive_types_are_recorded() {
        let mut program =
            parse("func main() { chan string c = chan(1); c <- \"a\"; string s = <-c; return; }")
                .unwrap();
        check(&mut program, &Library::new()).unwrap();
        let Stmt::Decl {
            value: Some(Expr::Recv { elem, .. }),
            ..
        } = &program.functions[0].body[2]
        else {
            panic!()
        };
        assert_eq!(elem, &Some(Type::Str));
    }

    #[test]
    fn for_loops_break_and_continue() {
        let good = r#"
            func main() {
                for (int i = 0; i < 3; i = i + 1) {
                    if (i == 1) { continue; }
                    while (true) { break; }
                }
                int n = 0;
                for (; n < 2; ) { n = n + 1; }
                for (n = 0; ; print(n)) { break; }
                return;
            }"#;
        assert_eq!(errors(good), Vec::<String>::new());
        assert_eq!(
            errors("func main() { break; return; }"),
            vec!["`break` is only allowed inside a loop"]
        );
        assert_eq!(
            errors("func f() { continue; return; } func main() { return; }"),
            vec!["`continue` is only allowed inside a loop"]
        );
        // The loop variable belongs to the loop.
        assert_eq!(
            errors("func main() { for (int i = 0; i < 2; i = i + 1) {} print(i); return; }"),
            vec!["undeclared variable `i`"]
        );
        assert_eq!(
            errors("func main() { for (int i = 0; i; i = i + 1) {} return; }"),
            vec!["expected a bool, found an int"]
        );
    }

    #[test]
    fn endless_loops_count_as_an_ending_unless_they_break() {
        assert_eq!(
            errors("func f() int { for (;;) { } } func main() { return; }"),
            Vec::<String>::new()
        );
        assert_eq!(
            errors("func f() int { while (true) { return 1; } } func main() { return; }"),
            Vec::<String>::new()
        );
        let msg = "function `f` must end with `return` (an int) on every path";
        assert_eq!(
            errors("func f() int { while (true) { break; } } func main() { return; }"),
            vec![msg]
        );
        assert_eq!(
            errors("func f() int { for (;;) { if (true) { break; } } } func main() { return; }"),
            vec![msg]
        );
        // A `break` in a nested loop leaves only that loop.
        assert_eq!(
            errors("func f() int { for (;;) { while (true) { break; } } } func main() { return; }"),
            Vec::<String>::new()
        );
    }

    #[test]
    fn numbers_convert_like_c() {
        let good = r#"
            func half(x float) float { return x / 2; }
            func main() {
                float f = 3;
                int i = 'a';
                char c = (char) (i + 1);
                print(half(5), f * i, c - 'a', 'b' > c, 1 == 1.0, (string) 1.5);
                print(1 << 3 | 1, ~i & 0xFF, (int) 2.7, (float) 'x', (int) true);
                return;
            }"#;
        assert_eq!(errors(good), Vec::<String>::new());
        assert_eq!(
            errors("func main() { char c = 65; return; }"),
            vec!["expected a char, found an int (convert it with a cast: `(char) ...`)"]
        );
        assert_eq!(
            errors("func main() { int i = 2.5; return; }"),
            vec!["expected an int, found a float (convert it with a cast: `(int) ...`)"]
        );
        assert_eq!(
            errors("func main() { print(2.5 % 2, 1.5 << 1); return; }"),
            vec![
                "`%` needs ints, found a float",
                "`<<` needs ints, found a float"
            ]
        );
        assert_eq!(
            errors("func main() { print((bool) 1, 1 + \"a\", true < false); return; }"),
            vec![
                "cannot cast an int to a bool",
                "`+` needs numbers, found a string",
                "`<` needs numbers, found a bool"
            ]
        );
    }

    #[test]
    fn tuples_and_multiple_returns() {
        let good = r#"
            struct Box { (int, string) tag; }
            func divmod(a int, b int) (int, int) { return (a / b, a % b); }
            func main() {
                int q, int r = divmod(7, 2);
                (int, float) t = (1, 2);
                t.0 = q + r;
                Box b;
                b.tag.1 = "x";
                ((int, int), bool) n = ((1, 2), true);
                print(t.1, n.0.1, b.tag == (0, "x"));
                return;
            }"#;
        assert_eq!(errors(good), Vec::<String>::new());
        assert_eq!(
            errors("func main() { (int, int) t = (1, 2); print(t.2); return; }"),
            vec!["(int, int) has parts `.0` to `.1`, not `.2`"]
        );
        assert_eq!(
            errors("func main() { int a, int b = (1, 2, 3); return; }"),
            vec!["expected a tuple (int, int), found a tuple (int, int, int)"]
        );
        assert_eq!(
            errors("func main() { int a, string b = (1, 2); return; }"),
            vec!["expected a string, found an int"]
        );
        assert_eq!(
            errors("struct S { (int, S) loop; } func main() { return; }"),
            vec!["struct `S` contains itself; structs are values, so it would be infinite"]
        );
    }

    #[test]
    fn exceptions_early_cpp_style() {
        let good = r#"
            struct Bad { int code; }
            func f(n int) int {
                if (n < 0) { throw Bad{code: n}; }
                throw "always";
            }
            func main() {
                try { f(1); } catch (Bad b) { print(b.code); } catch (Error e) { print(e.msg); }
                catch (...) { try { f(2); } catch (string s) { throw; } }
                return;
            }"#;
        assert_eq!(errors(good), Vec::<String>::new());
        assert_eq!(
            errors("func main() { throw; }"),
            vec!["`throw;` (throw again) is only allowed inside a catch"]
        );
        assert_eq!(
            errors("func main() { try { } catch (...) { } catch (int i) { } return; }"),
            vec!["`catch (...)` must be the last catch"]
        );
        assert_eq!(
            errors("func main() { try { } catch (int i) { } catch (int j) { } return; }"),
            vec!["an int is already caught above"]
        );
        assert_eq!(
            errors("struct Error { int x; } func main() { return; }"),
            vec!["`Error` is a built-in struct: `struct Error { string area; string msg; }`"]
        );
        // A try counts as an ending only if every part ends.
        assert_eq!(
            errors(
                "func f() int { try { return 1; } catch (...) { throw; } } func main() { return; }"
            ),
            Vec::<String>::new()
        );
        assert_eq!(
            errors("func f() int { try { return 1; } catch (...) { } } func main() { return; }"),
            vec!["function `f` must end with `return` (an int) on every path"]
        );
    }

    #[test]
    fn nil_only_in_optional_types() {
        let good = r#"
            struct Node { int v; Node? next; }
            func count(n Node?) int {
                if (n == nil) { return 0; }
                return 1 + count(n.next);
            }
            func main() {
                int? a = 1;
                float? f = 2;
                int? none;
                if (a != nil) { print(a + 1); } else { print(none); }
                print(f == 2, a == nil, (int) none, count(Node{v: 1}));
                return;
            }"#;
        assert_eq!(errors(good), Vec::<String>::new());
        assert_eq!(
            errors("func main() { int x = nil; return; }"),
            vec!["expected an int, found nil (only an optional type such as `int?` can hold nil)"]
        );
        assert_eq!(
            errors("func main() { int? x = 1; int y = x; return; }"),
            vec!["this int? may be nil: check it with `!= nil` first, or cast it with `(int) ...`"]
        );
        assert_eq!(
            errors("struct P { int x; } func main() { P? p; print(p.x); return; }"),
            vec!["this P? may be nil: check it with `!= nil` first, or cast it with `(P) ...`"]
        );
    }

    #[test]
    fn lists_dicts_and_sets() {
        let good = r#"
            struct P { int x; }
            struct Tree { int v; list Tree kids; }
            func main() {
                list int xs = [1, 2];
                xs = append(xs, 3);
                xs[0] = xs[1] + len(xs);
                list float fs = [1, 2.5];
                dict string int d = {};
                d["a"] = d["b"] + 1;
                delete(d, "a");
                set (int, int) s = {};
                s = append(s, (1, 2));
                list P ps = [P{x: 1}];
                ps[0].x = 2;
                for (int x in xs) { if (has(s, (x, x))) { break; } }
                for (char c in "abc") { continue; }
                for (string k in d) { print(k, d[k]); }
                print(xs + [4], fs, has("spine", "pi"), Tree{v: 1});
                return;
            }"#;
        assert_eq!(errors(good), Vec::<String>::new());
        assert_eq!(
            errors("func main() { print([]); return; }"),
            vec!["cannot tell what this list holds; declare it first, as in `list int xs = [];`"]
        );
        assert_eq!(
            errors("func main() { dict float int d; return; }"),
            vec![
                "`dict float int`: a float cannot be a key; keys and set elements are ints, chars, bools, strings, or tuples and structs of those"
            ]
        );
        assert_eq!(
            errors("func main() { string s = \"ab\"; s[0] = 'x'; return; }"),
            vec!["a string cannot be changed in place; build a new one"]
        );
        assert_eq!(
            errors("func main() { list int xs; for (string x in xs) { } return; }"),
            vec![
                "the loop variable `x` must be an int, the type the collection holds, not a string"
            ]
        );
        assert_eq!(
            errors("func main() { set int s; print(s[0]); return; }"),
            vec!["a set has no order, so it cannot be indexed; use `has(s, x)` or loop over it"]
        );
        assert_eq!(
            errors("func main() { delete([1], 0); return; }"),
            vec!["the first argument of `delete` must be a variable, a field or an element"]
        );
    }
}
