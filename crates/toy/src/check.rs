//! Static checks after parsing. Pure. Catches mistakes before any spin runs:
//! a missing `main`, unknown functions, wrong argument counts, duplicates.

use std::collections::{HashMap, HashSet};
use std::fmt;

use crate::ast::*;
use crate::lexer::Pos;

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

/// Built-in functions and how many arguments they take (`None` = any).
pub(crate) fn builtin_arity(name: &str) -> Option<Option<usize>> {
    match name {
        "print" => Some(None),
        "sleep" | "chan" | "close" | "len" => Some(Some(1)),
        _ => None,
    }
}

/// Check a parsed program. Returns every problem found, in source order.
pub fn check(program: &Program) -> Result<(), Vec<CheckError>> {
    let mut errors = Vec::new();
    let mut arity = HashMap::new();
    for f in &program.functions {
        if builtin_arity(&f.name).is_some() {
            errors.push(CheckError {
                msg: format!("`{}` is a built-in function", f.name),
                pos: f.pos,
            });
        } else if arity.insert(f.name.as_str(), f.params.len()).is_some() {
            errors.push(CheckError {
                msg: format!("function `{}` is defined twice", f.name),
                pos: f.pos,
            });
        }
        let mut seen = HashSet::new();
        for p in &f.params {
            if !seen.insert(p) {
                errors.push(CheckError {
                    msg: format!("parameter `{p}` appears twice"),
                    pos: f.pos,
                });
            }
        }
    }
    match program.functions.iter().find(|f| f.name == "main") {
        None => errors.push(CheckError {
            msg: "no `main` function".into(),
            pos: Pos { line: 1, col: 1 },
        }),
        Some(main) if !main.params.is_empty() => errors.push(CheckError {
            msg: "`main` must not take parameters".into(),
            pos: main.pos,
        }),
        Some(_) => {}
    }
    let checker = Checker { arity: &arity };
    for f in &program.functions {
        checker.stmts(&f.body, &mut errors);
    }
    errors.sort_by_key(|e| (e.pos.line, e.pos.col));
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

struct Checker<'a> {
    arity: &'a HashMap<&'a str, usize>,
}

impl Checker<'_> {
    fn stmts(&self, stmts: &[Stmt], errors: &mut Vec<CheckError>) {
        for stmt in stmts {
            match stmt {
                Stmt::Let { value, .. } | Stmt::Assign { value, .. } => self.expr(value, errors),
                Stmt::If {
                    cond,
                    then,
                    otherwise,
                } => {
                    self.expr(cond, errors);
                    self.stmts(then, errors);
                    if let Some(otherwise) = otherwise {
                        self.stmts(otherwise, errors);
                    }
                }
                Stmt::While { cond, body } => {
                    self.expr(cond, errors);
                    self.stmts(body, errors);
                }
                Stmt::Return { value, .. } => {
                    if let Some(value) = value {
                        self.expr(value, errors);
                    }
                }
                Stmt::Spin { call } => self.call(call, errors),
                Stmt::Yield { .. } => {}
                Stmt::Send { chan, value, .. } => {
                    self.expr(chan, errors);
                    self.expr(value, errors);
                }
                Stmt::Expr(expr) => self.expr(expr, errors),
                Stmt::Block(stmts) => self.stmts(stmts, errors),
            }
        }
    }

    fn expr(&self, expr: &Expr, errors: &mut Vec<CheckError>) {
        match expr {
            Expr::Call(call) => self.call(call, errors),
            Expr::Unary { expr, .. } => self.expr(expr, errors),
            Expr::Binary { left, right, .. } => {
                self.expr(left, errors);
                self.expr(right, errors);
            }
            Expr::Int(_) | Expr::Str(_) | Expr::Bool(_) | Expr::Nil | Expr::Var { .. } => {}
        }
    }

    fn call(&self, call: &Call, errors: &mut Vec<CheckError>) {
        for arg in &call.args {
            self.expr(arg, errors);
        }
        let expected = match builtin_arity(&call.name) {
            Some(arity) => arity,
            None => match self.arity.get(call.name.as_str()) {
                Some(n) => Some(*n),
                None => {
                    errors.push(CheckError {
                        msg: format!("unknown function `{}`", call.name),
                        pos: call.pos,
                    });
                    return;
                }
            },
        };
        if let Some(n) = expected.filter(|n| *n != call.args.len()) {
            let msg = format!(
                "`{}` takes {n} argument(s), got {}",
                call.name,
                call.args.len()
            );
            errors.push(CheckError { msg, pos: call.pos });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse;

    fn errors(src: &str) -> Vec<String> {
        check(&parse(src).unwrap())
            .err()
            .unwrap_or_default()
            .into_iter()
            .map(|e| e.msg)
            .collect()
    }

    #[test]
    fn a_good_program_passes() {
        assert!(
            errors("fn f(a) { return a; } fn main() { spin f(1); print(f(2), 3); }").is_empty()
        );
    }

    #[test]
    fn finds_missing_main_unknown_calls_and_arity() {
        assert_eq!(errors("fn f() {}"), ["no `main` function"]);
        assert_eq!(errors("fn main() { g(); }"), ["unknown function `g`"]);
        assert_eq!(
            errors("fn f(a) {} fn main() { spin f(); }"),
            ["`f` takes 1 argument(s), got 0"]
        );
        assert_eq!(
            errors("fn main() { sleep(); }"),
            ["`sleep` takes 1 argument(s), got 0"]
        );
    }

    #[test]
    fn finds_duplicates() {
        assert_eq!(
            errors("fn main() {} fn main() {}"),
            ["function `main` is defined twice"]
        );
        assert_eq!(
            errors("fn f(a, a) {} fn main() {}"),
            ["parameter `a` appears twice"]
        );
        assert_eq!(
            errors("fn print() {} fn main() {}"),
            ["`print` is a built-in function"]
        );
    }
}
