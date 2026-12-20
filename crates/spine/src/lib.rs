//! Spine: a small C-like language that runs on spinor.
//!
//! ```text
//! struct Point { int x; int y; }
//!
//! func producer(c chan Point) {
//!     c <- Point{x: 1, y: 2};
//!     close(c);
//!     return;
//! }
//!
//! func main() {
//!     chan Point c = chan(0);
//!     spin producer(c);
//!     print(<-c);
//!     return;
//! }
//! ```
//!
//! The pipeline is `lex` -> `parse` -> `check` (all pure) -> `run`.
//! Spine is one client of spinor: spinor knows nothing about Spine.

pub mod ast;
pub mod check;
pub mod format;
pub mod input;
pub mod interp;
pub mod lexer;
pub mod native;
pub mod parser;
pub mod value;

use std::fmt;

pub use interp::{Options, Output, RunError, RuntimeError, Thrown};

/// A problem found before running: a syntax error or a type error.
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

/// Parse and type-check a program that uses only the language itself.
pub fn compile(src: &str) -> Result<ast::Program, Vec<CompileError>> {
    compile_with(src, &native::Library::new())
}

/// Parse and type-check a program that may call a library's functions.
/// Run it with the same library.
pub fn compile_with(src: &str, lib: &native::Library) -> Result<ast::Program, Vec<CompileError>> {
    let mut program = parser::parse(src).map_err(|e| {
        vec![CompileError {
            msg: e.msg,
            pos: e.pos,
        }]
    })?;
    check::check(&mut program, lib).map_err(|errs| {
        errs.into_iter()
            .map(|e| CompileError {
                msg: e.msg,
                pos: e.pos,
            })
            .collect::<Vec<_>>()
    })?;
    Ok(program)
}
