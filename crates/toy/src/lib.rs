//! toy (working name): a tiny C-like language for trying spinor.
//!
//! ```text
//! fn main() {
//!     let c = chan(0);
//!     spin producer(c);
//!     print(<-c);
//! }
//! fn producer(c) { c <- 42; }
//! ```
//!
//! The pipeline is `lex` -> `parse` -> `check` (all pure) -> `run`.

pub mod ast;
pub mod check;
pub mod interp;
pub mod lexer;
pub mod parser;
pub mod value;

use std::fmt;

pub use interp::{Options, Output, RunError, RuntimeError};

/// A problem found before running: a syntax error or a failed check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompileError {
    pub msg: String,
    pub pos: lexer::Pos,
}

impl fmt::Display for CompileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.pos, self.msg)
    }
}

/// Parse and check a program.
pub fn compile(src: &str) -> Result<ast::Program, Vec<CompileError>> {
    let program = parser::parse(src).map_err(|e| {
        vec![CompileError {
            msg: e.msg,
            pos: e.pos,
        }]
    })?;
    check::check(&program).map_err(|errs| {
        errs.into_iter()
            .map(|e| CompileError {
                msg: e.msg,
                pos: e.pos,
            })
            .collect::<Vec<_>>()
    })?;
    Ok(program)
}
