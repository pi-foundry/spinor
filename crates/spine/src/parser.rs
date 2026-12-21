//! Tokens to a syntax tree, by recursive descent. Pure.
//!
//! Grammar (lowest precedence first):
//!
//! ```text
//! program  = (struct | function)*
//! struct   = "struct" Name "{" (type name ";")* "}"
//! function = "func" name "(" (name type ("," name type)*)? ")" type? block
//! type     = base "?"?
//! base     = "int" | "float" | "char" | "bool" | "string" | "nil" | "chan" type
//!          | "list" type | "set" type | "dict" type type
//!          | Name | "(" type ("," type)+ ")"
//! block    = "{" stmt* "}"
//! stmt     = simple ";"
//!          | "if" "(" expr ")" block ("else" (block | if))?
//!          | "while" "(" expr ")" block | "return" expr? ";"
//!          | "for" "(" simple? ";" expr? ";" simple? ")" block
//!          | "for" "(" type name "in" expr ")" block
//!          | "break" ";" | "continue" ";"
//!          | "try" block ("catch" "(" (type name | "...") ")" block)+
//!          | "throw" expr? ";"
//!          | "spin" call ";" | "yield" ";" | block
//! simple   = type name ("=" expr)? | type name ("," type name)+ "=" expr
//!          | place "=" expr | expr "<-" expr | expr
//! place    = name ("." field | "[" expr "]")*;  field = name | INT
//! expr     = or;  or = and ("||" and)*;  and = bor ("&&" bor)*
//! bor      = bxor ("|" bxor)*;  bxor = band ("^" band)*;  band = eq ("&" eq)*
//! eq       = cmp (("==" | "!=") cmp)*;  cmp = shift (("<" | "<=" | ">" | ">=") shift)*
//! shift    = sum (("<<" | ">>") sum)*
//! sum      = term (("+" | "-") term)*;  term = unary (("*" | "/" | "%") unary)*
//! unary    = ("!" | "-" | "~" | "<-") unary | "(" type ")" unary | postfix
//! postfix  = primary ("." field | "[" expr "]")*
//! primary  = INT | FLOAT | CHAR | STRING | "true" | "false" | "nil" | name | call | "chan" "(" expr ")"
//!          | Name "{" (name ":" expr ("," name ":" expr)* ","?)? "}" | "(" expr ")"
//!          | "(" expr ("," expr)+ ")" | "[" (expr ("," expr)* ","?)? "]"
//!          | "{" (expr ("," expr)* ","?)? "}" | "{" expr ":" expr ("," expr ":" expr)* ","? "}"
//! ```
//!
//! `Name` starts with a capital letter (struct names); `name` starts with
//! a lowercase letter or `_` (functions, variables, parameters, fields).

use std::fmt;
use std::sync::Arc;

use crate::ast::*;
use crate::lexer::{InterpPart, LexError, Pos, Tok, Token, lex};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub msg: String,
    pub pos: Pos,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.pos, self.msg)
    }
}

impl From<LexError> for ParseError {
    fn from(err: LexError) -> Self {
        ParseError {
            msg: err.msg,
            pos: err.pos,
        }
    }
}

/// A struct (type) name: a capital letter first, and not a constant name.
fn is_capitalized(name: &str) -> bool {
    name.chars().next().is_some_and(char::is_uppercase) && !is_constant_name(name)
}

/// Parse a whole program.
pub fn parse(src: &str) -> Result<Program, ParseError> {
    let tokens = lex(src)?;
    let mut parser = Parser { tokens, i: 0 };
    let mut program = Program::default();
    loop {
        match parser.peek() {
            Tok::Eof => return Ok(program),
            Tok::Struct => program.structs.push(parser.struct_def()?),
            Tok::Func => program.functions.push(parser.function()?),
            _ if parser.at_type() => program.globals.push(parser.global()?),
            _ => {
                return Err(parser.error(
                    "expected `func`, `struct`, or a constant such as `int MAX = 10;`".into(),
                ));
            }
        }
    }
}

/// A stdlib constant's declaration, as `Library::constant` reads it:
/// `int EOF`, `File stdin`.
pub fn parse_declaration(text: &str) -> Result<(Type, String), ParseError> {
    let tokens = lex(text)?;
    let mut p = Parser { tokens, i: 0 };
    let ty = p.ty()?;
    let name = match p.peek().clone() {
        Tok::Ident(name) => {
            p.advance();
            name
        }
        _ => return Err(p.error("expected the constant's name".into())),
    };
    p.expect(Tok::Eof, "after the declaration")?;
    Ok((ty, name))
}

/// A stdlib function's signature, as `Library::func` reads it:
/// `sqrt(x float) float`, `sum(xs list T) T`, `printf(f string, args
/// ...any) int`. Single capital letters are type variables.
pub fn parse_signature(text: &str) -> Result<crate::native::Signature, ParseError> {
    let tokens = lex(text)?;
    let mut p = Parser { tokens, i: 0 };
    let name = p.name("for the function")?;
    p.expect(Tok::LParen, "after the function name")?;
    let mut params = Vec::new();
    let mut variadic = None;
    let mut variadic_out = false;
    let mut out_params = Vec::new();
    if !p.eat(&Tok::RParen) {
        loop {
            p.name("for the parameter")?;
            let rest = p.eat(&Tok::Ellipsis);
            let out = p.eat(&Tok::Amp);
            if rest {
                variadic_out = out;
            }
            let ty = if matches!(p.peek(), Tok::Ident(n) if n == "any") {
                p.advance();
                Type::Any
            } else {
                type_vars(p.ty()?)
            };
            if rest {
                variadic = Some(ty);
                p.expect(Tok::RParen, "after the `...` parameter, which comes last")?;
                break;
            }
            params.push(ty);
            out_params.push(out);
            if p.eat(&Tok::RParen) {
                break;
            }
            p.expect(Tok::Comma, "between parameters")?;
        }
    }
    let ret = if p.peek() == &Tok::Eof {
        None
    } else {
        Some(type_vars(p.ty()?))
    };
    p.expect(Tok::Eof, "after the signature")?;
    Ok(crate::native::Signature {
        name,
        params,
        variadic,
        variadic_out,
        out_params,
        ret,
    })
}

/// `T`, `K`, `V`: a single capital letter in a signature is a type variable.
fn type_vars(ty: Type) -> Type {
    let boxed = |t: Box<Type>| Box::new(type_vars(*t));
    match ty {
        Type::Struct(name) if name.len() == 1 => Type::Var(name),
        Type::Chan(t) => Type::Chan(boxed(t)),
        Type::List(t) => Type::List(boxed(t)),
        Type::Set(t) => Type::Set(boxed(t)),
        Type::Optional(t) => Type::Optional(boxed(t)),
        Type::Dict(k, v) => Type::Dict(boxed(k), boxed(v)),
        Type::Tuple(items) => Type::Tuple(items.into_iter().map(type_vars).collect()),
        Type::Func(params, ret) => {
            Type::Func(params.into_iter().map(type_vars).collect(), ret.map(boxed))
        }
        other => other,
    }
}

struct Parser {
    tokens: Vec<Token>,
    i: usize,
}

type PResult<T> = Result<T, ParseError>;

impl Parser {
    fn peek(&self) -> &Tok {
        &self.tokens[self.i].tok
    }

    fn peek_at(&self, ahead: usize) -> &Tok {
        let last = self.tokens.len() - 1;
        &self.tokens[(self.i + ahead).min(last)].tok
    }

    fn pos(&self) -> Pos {
        self.tokens[self.i].pos
    }

    fn advance(&mut self) -> Token {
        let token = self.tokens[self.i].clone();
        if self.i < self.tokens.len() - 1 {
            self.i += 1;
        }
        token
    }

    fn eat(&mut self, tok: &Tok) -> bool {
        if self.peek() == tok {
            self.advance();
            true
        } else {
            false
        }
    }

    fn expect(&mut self, tok: Tok, context: &str) -> PResult<Pos> {
        let pos = self.pos();
        if self.eat(&tok) {
            Ok(pos)
        } else {
            Err(self.error(format!("expected {tok} {context}")))
        }
    }

    fn error(&self, msg: String) -> ParseError {
        ParseError {
            msg: format!("{msg}, found {}", self.peek()),
            pos: self.pos(),
        }
    }

    /// `int MAX = 10;` at the top level.
    fn global(&mut self) -> PResult<Global> {
        let pos = self.pos();
        let ty = self.ty()?;
        let name_pos = self.pos();
        let name = self.var_name("for the constant")?;
        if !is_constant_name(&name) {
            return Err(ParseError {
                msg: format!(
                    "a top-level variable must be a constant, named in capitals such as `{}`: spins share only channels",
                    name.to_uppercase()
                ),
                pos: name_pos,
            });
        }
        self.expect(
            Tok::Assign,
            "after the constant's name: a constant needs a value",
        )?;
        let value = self.expr()?;
        self.expect(Tok::Semi, "after the constant")?;
        Ok(Global {
            ty,
            name,
            value,
            pos,
        })
    }

    /// A variable's name: lowercase, or a constant's (`MAX`).
    fn var_name(&mut self, context: &str) -> PResult<String> {
        match self.peek().clone() {
            Tok::Ident(name) if is_constant_name(&name) => {
                self.advance();
                Ok(name)
            }
            _ => self.name(context),
        }
    }

    /// A lowercase name: function, variable, parameter or field.
    fn name(&mut self, context: &str) -> PResult<String> {
        let pos = self.pos();
        match self.peek().clone() {
            Tok::Ident(name) if is_constant_name(&name) => Err(ParseError {
                msg: format!(
                    "`{name}` is written like a constant; only variables can be constants (use a lowercase name {context})"
                ),
                pos,
            }),
            Tok::Ident(name) if is_capitalized(&name) => Err(ParseError {
                msg: format!(
                    "`{name}` starts with a capital letter; only struct names do (use a lowercase name {context})"
                ),
                pos,
            }),
            Tok::Ident(name) => {
                self.advance();
                Ok(name)
            }
            _ => Err(self.error(format!("expected a name {context}"))),
        }
    }

    /// A field after `.`: a name, or a tuple part's number (`t.0`).
    fn field_name(&mut self) -> PResult<String> {
        if let Tok::Int(n) = self.peek().clone() {
            self.advance();
            return Ok(n.to_string());
        }
        self.name("for the field")
    }

    /// Whether a declaration starts here: a type followed by a name.
    fn at_type(&self) -> bool {
        match self.peek() {
            // A type keyword can only start a declaration, so a missing
            // name gets a clear error.
            Tok::IntType
            | Tok::FloatType
            | Tok::CharType
            | Tok::BoolType
            | Tok::StringType
            | Tok::List
            | Tok::Dict
            | Tok::Set => true,
            // `nil n;` declares a variable of the nil type.
            Tok::Nil => matches!(self.peek_at(1), Tok::Ident(_) | Tok::Question),
            // `chan int c` and `chan (int, int) c` are types; `chan(0)` is
            // the constructor.
            Tok::Chan => {
                self.peek_at(1) != &Tok::LParen
                    || self
                        .skip_type(0)
                        .is_some_and(|k| matches!(self.peek_at(k), Tok::Ident(_)))
            }
            // `Point p` and `(int, string) t` are declarations; `Point{...}`
            // and `(a, b)` are values.
            _ => self
                .skip_type(0)
                .is_some_and(|k| matches!(self.peek_at(k), Tok::Ident(_))),
        }
    }

    /// If a type starts `k` tokens ahead, how many tokens ahead it ends.
    fn skip_type(&self, k: usize) -> Option<usize> {
        let end = self.skip_base_type(k)?;
        Some(if self.peek_at(end) == &Tok::Question {
            end + 1
        } else {
            end
        })
    }

    fn skip_base_type(&self, k: usize) -> Option<usize> {
        match self.peek_at(k) {
            Tok::IntType
            | Tok::FloatType
            | Tok::CharType
            | Tok::BoolType
            | Tok::StringType
            | Tok::Nil => Some(k + 1),
            Tok::Chan | Tok::List | Tok::Set => self.skip_type(k + 1),
            Tok::Dict => self.skip_type(self.skip_type(k + 1)?),
            Tok::Ident(name) if is_capitalized(name) => Some(k + 1),
            // `func(int, string) bool`, `func()`
            Tok::Func => {
                if self.peek_at(k + 1) != &Tok::LParen {
                    return None;
                }
                let mut k = k + 2;
                if self.peek_at(k) != &Tok::RParen {
                    k = self.skip_type(k)?;
                    while self.peek_at(k) == &Tok::Comma {
                        k = self.skip_type(k + 1)?;
                    }
                    if self.peek_at(k) != &Tok::RParen {
                        return None;
                    }
                }
                k += 1;
                Some(self.skip_type(k).unwrap_or(k))
            }
            Tok::LParen => {
                let mut k = self.skip_type(k + 1)?;
                let mut parts = 1;
                while self.peek_at(k) == &Tok::Comma {
                    k = self.skip_type(k + 1)?;
                    parts += 1;
                }
                (parts >= 2 && self.peek_at(k) == &Tok::RParen).then_some(k + 1)
            }
            _ => None,
        }
    }

    /// A type, with `?` for an optional one (`int?`, `Point?`).
    fn ty(&mut self) -> PResult<Type> {
        let ty = self.base_type()?;
        if self.eat(&Tok::Question) {
            if self.peek() == &Tok::Question {
                return Err(self.error("a type takes one `?`".into()));
            }
            return Ok(Type::Optional(Box::new(ty)));
        }
        Ok(ty)
    }

    fn base_type(&mut self) -> PResult<Type> {
        let pos = self.pos();
        let ty = match self.peek().clone() {
            Tok::IntType => Type::Int,
            Tok::Nil => Type::Nil,
            Tok::FloatType => Type::Float,
            Tok::CharType => Type::Char,
            Tok::BoolType => Type::Bool,
            Tok::StringType => Type::Str,
            Tok::Chan => {
                self.advance();
                return Ok(Type::Chan(Box::new(self.ty()?)));
            }
            Tok::List => {
                self.advance();
                return Ok(Type::List(Box::new(self.ty()?)));
            }
            Tok::Set => {
                self.advance();
                return Ok(Type::Set(Box::new(self.ty()?)));
            }
            Tok::Dict => {
                self.advance();
                let key = self.ty()?;
                return Ok(Type::Dict(Box::new(key), Box::new(self.ty()?)));
            }
            Tok::Ident(name) if is_capitalized(&name) => Type::Struct(name),
            Tok::Func => {
                self.advance();
                self.expect(Tok::LParen, "after `func` in a function type")?;
                let mut params = Vec::new();
                if !self.eat(&Tok::RParen) {
                    loop {
                        params.push(self.ty()?);
                        if self.eat(&Tok::RParen) {
                            break;
                        }
                        self.expect(Tok::Comma, "between parameter types")?;
                    }
                }
                // A result type follows when a type starts here; a name
                // (`func(int) f`) means there is none.
                let ret = if self.skip_type(0).is_some() {
                    Some(Box::new(self.ty()?))
                } else {
                    None
                };
                return Ok(Type::Func(params, ret));
            }
            Tok::LParen => {
                self.advance();
                let mut items = vec![self.ty()?];
                while self.eat(&Tok::Comma) {
                    items.push(self.ty()?);
                }
                self.expect(Tok::RParen, "to close the tuple type")?;
                if items.len() < 2 {
                    return Err(ParseError {
                        msg: "a tuple type has two or more parts, as in `(int, string)`".into(),
                        pos,
                    });
                }
                return Ok(Type::Tuple(items));
            }
            Tok::Ident(name) => {
                return Err(ParseError {
                    msg: format!(
                        "expected a type, found name `{name}` (struct names start with a capital letter)"
                    ),
                    pos,
                });
            }
            _ => {
                return Err(self.error(
                    "expected a type (int, float, char, bool, string, chan T, list T, dict K V, set T, a tuple or a struct name)"
                        .into(),
                ));
            }
        };
        self.advance();
        Ok(ty)
    }

    fn struct_def(&mut self) -> PResult<StructDef> {
        let pos = self.expect(Tok::Struct, "")?;
        let name = match self.peek().clone() {
            Tok::Ident(name) if is_capitalized(&name) => {
                self.advance();
                name
            }
            Tok::Ident(name) if is_constant_name(&name) => {
                return Err(ParseError {
                    msg: format!(
                        "`{name}` is written like a constant; a struct name has a lowercase letter, such as `Http`"
                    ),
                    pos: self.pos(),
                });
            }
            Tok::Ident(name) => {
                return Err(ParseError {
                    msg: format!("struct names start with a capital letter: `{name}`"),
                    pos: self.pos(),
                });
            }
            _ => return Err(self.error("expected a struct name after `struct`".into())),
        };
        self.expect(Tok::LBrace, "after the struct name")?;
        let mut fields = Vec::new();
        while !self.eat(&Tok::RBrace) {
            let ty = self.ty()?;
            let field = self.name("for the field")?;
            self.expect(Tok::Semi, "after the field")?;
            fields.push((field, ty));
        }
        Ok(StructDef { name, fields, pos })
    }

    fn function(&mut self) -> PResult<Function> {
        let pos = self.expect(Tok::Func, "to start a function")?;
        let name = self.name("for the function")?;
        self.expect(Tok::LParen, "after the function name")?;
        let mut params = Vec::new();
        if !self.eat(&Tok::RParen) {
            loop {
                let name = self.name("for the parameter")?;
                let ty = self.ty()?;
                params.push(Param { name, ty });
                if self.eat(&Tok::RParen) {
                    break;
                }
                self.expect(Tok::Comma, "between parameters")?;
            }
        }
        let ret = if self.peek() == &Tok::LBrace {
            None
        } else {
            Some(self.ty()?)
        };
        let body = self.block()?;
        Ok(Function {
            name,
            params,
            ret,
            body,
            pos,
        })
    }

    fn block(&mut self) -> PResult<Vec<Stmt>> {
        self.expect(Tok::LBrace, "to open a block")?;
        let mut stmts = Vec::new();
        while !self.eat(&Tok::RBrace) {
            if self.peek() == &Tok::Eof {
                return Err(self.error("expected `}` to close the block".into()));
            }
            stmts.push(self.stmt()?);
        }
        Ok(stmts)
    }

    fn stmt(&mut self) -> PResult<Stmt> {
        let pos = self.pos();
        match self.peek().clone() {
            Tok::If => self.if_stmt(),
            Tok::While => {
                self.advance();
                self.expect(Tok::LParen, "after `while`")?;
                let cond = self.expr()?;
                self.expect(Tok::RParen, "after the condition")?;
                let body = self.block()?;
                Ok(Stmt::While { cond, body })
            }
            Tok::For => self.for_stmt(),
            Tok::Try => self.try_stmt(),
            Tok::Throw => {
                self.advance();
                let value = if self.peek() == &Tok::Semi {
                    None
                } else {
                    Some(self.expr()?)
                };
                self.expect(Tok::Semi, "after `throw`")?;
                Ok(Stmt::Throw {
                    value,
                    ty: None,
                    pos,
                })
            }
            Tok::Break => {
                self.advance();
                self.expect(Tok::Semi, "after `break`")?;
                Ok(Stmt::Break { pos })
            }
            Tok::Continue => {
                self.advance();
                self.expect(Tok::Semi, "after `continue`")?;
                Ok(Stmt::Continue { pos })
            }
            Tok::Return => {
                self.advance();
                let value = if self.peek() == &Tok::Semi {
                    None
                } else {
                    Some(self.expr()?)
                };
                self.expect(Tok::Semi, "after `return`")?;
                Ok(Stmt::Return { value, pos })
            }
            Tok::Spin => {
                self.advance();
                let call = match self.peek().clone() {
                    Tok::Ident(name) if self.peek_at(1) == &Tok::LParen => {
                        let pos = self.pos();
                        self.advance();
                        self.call(name, pos)?
                    }
                    _ => return Err(self.error("expected a function call after `spin`".into())),
                };
                self.expect(Tok::Semi, "after the spin call")?;
                Ok(Stmt::Spin { call })
            }
            Tok::Yield => {
                self.advance();
                self.expect(Tok::Semi, "after `yield`")?;
                Ok(Stmt::Yield { pos })
            }
            Tok::LBrace => Ok(Stmt::Block(self.block()?)),
            _ => {
                let stmt = self.simple_stmt()?;
                let context = match stmt {
                    Stmt::Decl { .. } | Stmt::DeclTuple { .. } => "after the declaration",
                    Stmt::Assign { .. } => "after the assignment",
                    Stmt::Send { .. } => "after the send",
                    _ => "after the expression",
                };
                self.expect(Tok::Semi, context)?;
                Ok(stmt)
            }
        }
    }

    /// A declaration, an assignment, a send or an expression, without the
    /// `;`. These are also the parts of a `for` header.
    fn simple_stmt(&mut self) -> PResult<Stmt> {
        let pos = self.pos();
        if self.at_type() {
            let ty = self.ty()?;
            let name = self.var_name("for the variable")?;
            if self.peek() == &Tok::Comma {
                let mut vars = vec![(ty, name)];
                while self.eat(&Tok::Comma) {
                    if !self.at_type() {
                        return Err(self.error(
                            "expected another typed variable, as in `int q, int r = f();`".into(),
                        ));
                    }
                    let ty = self.ty()?;
                    vars.push((ty, self.var_name("for the variable")?));
                }
                self.expect(
                    Tok::Assign,
                    "after the variables: they take their values from a tuple",
                )?;
                let value = self.expr()?;
                return Ok(Stmt::DeclTuple { vars, value, pos });
            }
            let value = if self.eat(&Tok::Assign) {
                Some(self.expr()?)
            } else {
                None
            };
            return Ok(Stmt::Decl {
                ty,
                name,
                value,
                pos,
            });
        }
        let expr = self.expr()?;
        if self.peek() == &Tok::Assign {
            let Some(target) = as_place(&expr) else {
                return Err(ParseError {
                    msg: "cannot assign to this: only to a variable, a field or an element (`x`, `p.x`, `xs[i]`)".into(),
                    pos,
                });
            };
            self.advance();
            let value = self.expr()?;
            return Ok(Stmt::Assign { target, value, pos });
        }
        if self.peek() == &Tok::Arrow {
            let arrow = self.pos();
            self.advance();
            let value = self.expr()?;
            return Ok(Stmt::Send {
                chan: expr,
                value,
                pos: arrow,
            });
        }
        Ok(Stmt::Expr(expr))
    }

    /// `try { ... } catch (T name) { ... } ... catch (...) { ... }`
    fn try_stmt(&mut self) -> PResult<Stmt> {
        let pos = self.expect(Tok::Try, "")?;
        let body = self.block()?;
        let mut catches = Vec::new();
        while self.peek() == &Tok::Catch {
            let pos = self.pos();
            self.advance();
            self.expect(Tok::LParen, "after `catch`")?;
            let (ty, name) = if self.eat(&Tok::Ellipsis) {
                (None, None)
            } else {
                let ty = self.ty()?;
                let name = self.name("for the caught value")?;
                (Some(ty), Some(name))
            };
            self.expect(Tok::RParen, "after the caught type")?;
            let body = self.block()?;
            catches.push(Catch {
                ty,
                name,
                body,
                pos,
            });
        }
        if catches.is_empty() {
            return Err(self.error("expected `catch` after the `try` block".into()));
        }
        Ok(Stmt::Try { body, catches, pos })
    }

    /// `for (init; cond; step) { ... }`, with each part optional.
    fn for_stmt(&mut self) -> PResult<Stmt> {
        self.expect(Tok::For, "")?;
        self.expect(Tok::LParen, "after `for`")?;
        if self.at_type()
            && let Some(k) = self.skip_type(0)
            && self.peek_at(k + 1) == &Tok::In
        {
            let pos = self.pos();
            let ty = self.ty()?;
            let name = self.name("for the loop variable")?;
            self.expect(Tok::In, "")?;
            let iter = self.expr()?;
            self.expect(Tok::RParen, "after the collection in `for (... in ...)`")?;
            let body = self.block()?;
            return Ok(Stmt::ForIn {
                ty,
                name,
                iter,
                body,
                pos,
            });
        }
        let init = if self.peek() == &Tok::Semi {
            None
        } else {
            Some(Box::new(self.simple_stmt()?))
        };
        self.expect(Tok::Semi, "after the first part of `for`")?;
        let cond = if self.peek() == &Tok::Semi {
            None
        } else {
            Some(self.expr()?)
        };
        self.expect(Tok::Semi, "after the condition of `for`")?;
        let step = if self.peek() == &Tok::RParen {
            None
        } else {
            let stmt = self.simple_stmt()?;
            if let Stmt::Decl { pos, .. } = stmt {
                return Err(ParseError {
                    msg: "the last part of `for` cannot declare a variable".into(),
                    pos,
                });
            }
            Some(Box::new(stmt))
        };
        self.expect(Tok::RParen, "after the `for` header")?;
        let body = self.block()?;
        Ok(Stmt::For {
            init,
            cond,
            step,
            body,
        })
    }

    fn if_stmt(&mut self) -> PResult<Stmt> {
        self.expect(Tok::If, "")?;
        self.expect(Tok::LParen, "after `if`")?;
        let cond = self.expr()?;
        self.expect(Tok::RParen, "after the condition")?;
        let then = self.block()?;
        let otherwise = if self.eat(&Tok::Else) {
            if self.peek() == &Tok::If {
                Some(vec![self.if_stmt()?])
            } else {
                Some(self.block()?)
            }
        } else {
            None
        };
        Ok(Stmt::If {
            cond,
            then,
            otherwise,
        })
    }

    fn call(&mut self, name: String, pos: Pos) -> PResult<Call> {
        self.expect(Tok::LParen, "to start the arguments")?;
        let mut args = Vec::new();
        if !self.eat(&Tok::RParen) {
            loop {
                // `&x`: C's address-of, accepted before an argument that a
                // stdlib function stores into (`scanf("%d", &n)`).
                let pos = self.pos();
                if self.eat(&Tok::Amp) {
                    let expr = self.unary()?;
                    args.push(Expr::AddrOf {
                        expr: Box::new(expr),
                        pos,
                    });
                } else {
                    args.push(self.expr()?);
                }
                if self.eat(&Tok::RParen) {
                    break;
                }
                self.expect(Tok::Comma, "between arguments")?;
            }
        }
        Ok(Call {
            name,
            args,
            pos,
            ret: None,
        })
    }

    fn expr(&mut self) -> PResult<Expr> {
        self.binary(0)
    }

    /// Precedence climbing over the binary operator levels.
    fn binary(&mut self, level: usize) -> PResult<Expr> {
        const LEVELS: &[&[(Tok, BinaryOp)]] = &[
            &[(Tok::OrOr, BinaryOp::Or)],
            &[(Tok::AndAnd, BinaryOp::And)],
            &[(Tok::Pipe, BinaryOp::BitOr)],
            &[(Tok::Caret, BinaryOp::BitXor)],
            &[(Tok::Amp, BinaryOp::BitAnd)],
            &[(Tok::Eq, BinaryOp::Eq), (Tok::Ne, BinaryOp::Ne)],
            &[
                (Tok::Lt, BinaryOp::Lt),
                (Tok::Le, BinaryOp::Le),
                (Tok::Gt, BinaryOp::Gt),
                (Tok::Ge, BinaryOp::Ge),
            ],
            &[(Tok::Shl, BinaryOp::Shl), (Tok::Shr, BinaryOp::Shr)],
            &[(Tok::Plus, BinaryOp::Add), (Tok::Minus, BinaryOp::Sub)],
            &[
                (Tok::Star, BinaryOp::Mul),
                (Tok::Slash, BinaryOp::Div),
                (Tok::Percent, BinaryOp::Rem),
            ],
        ];
        if level == LEVELS.len() {
            return self.unary();
        }
        let mut left = self.binary(level + 1)?;
        loop {
            let Some(&(_, op)) = LEVELS[level].iter().find(|(tok, _)| tok == self.peek()) else {
                return Ok(left);
            };
            let pos = self.pos();
            self.advance();
            let right = self.binary(level + 1)?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
                pos,
            };
        }
    }

    fn unary(&mut self) -> PResult<Expr> {
        let pos = self.pos();
        let op = match self.peek() {
            Tok::Bang => UnaryOp::Not,
            Tok::Minus => UnaryOp::Neg,
            Tok::Tilde => UnaryOp::BitNot,
            // `(float) n`: a cast to one of the simple types.
            Tok::LParen if self.at_cast() => {
                self.advance();
                let to = self.ty()?;
                self.expect(Tok::RParen, "after the type in a cast")?;
                let expr = self.unary()?;
                return Ok(Expr::Cast {
                    to,
                    expr: Box::new(expr),
                    pos,
                });
            }
            Tok::Arrow => {
                self.advance();
                let chan = self.unary()?;
                return Ok(Expr::Recv {
                    chan: Box::new(chan),
                    elem: None,
                    pos,
                });
            }
            _ => return self.postfix(),
        };
        self.advance();
        let expr = self.unary()?;
        Ok(Expr::Unary {
            op,
            expr: Box::new(expr),
            pos,
        })
    }

    /// `(int)`, `(float)`, `(Point)`, `(string)` and the like start a cast:
    /// a type alone in parentheses.
    fn at_cast(&self) -> bool {
        // `(nil)` alone is the value nil in parentheses.
        self.skip_type(1).is_some_and(|k| {
            self.peek_at(k) == &Tok::RParen && !(k == 2 && self.peek_at(1) == &Tok::Nil)
        })
    }

    fn postfix(&mut self) -> PResult<Expr> {
        let mut expr = self.primary()?;
        loop {
            let pos = self.pos();
            if self.eat(&Tok::Dot) {
                let field = self.field_name()?;
                expr = Expr::Field {
                    expr: Box::new(expr),
                    field,
                    pos,
                };
            } else if self.eat(&Tok::LBracket) {
                let index = self.expr()?;
                self.expect(Tok::RBracket, "to close the index")?;
                expr = Expr::Index {
                    expr: Box::new(expr),
                    index: Box::new(index),
                    zero: None,
                    pos,
                };
            } else if self.peek() == &Tok::LParen
                && matches!(
                    expr,
                    Expr::Call(_)
                        | Expr::Apply { .. }
                        | Expr::Field { .. }
                        | Expr::Index { .. }
                        | Expr::Lambda(_)
                )
            {
                // Calling a function value: `make_adder(2)(3)`,
                // `handlers[i](req)`, `s.f(x)`.
                let call = self.call(String::new(), pos)?;
                expr = Expr::Apply {
                    callee: Box::new(expr),
                    args: call.args,
                    pos,
                };
            } else {
                return Ok(expr);
            }
        }
    }

    /// `func (x int, y int) int { ... }`, after `func`.
    fn lambda(&mut self, pos: Pos) -> PResult<Expr> {
        self.expect(Tok::Func, "")?;
        if !matches!(self.peek(), Tok::LParen) {
            return Err(self.error(
                "a function literal has no name: `func (x int) int { ... }`; named functions are declared at the top level"
                    .into(),
            ));
        }
        self.advance();
        let mut params = Vec::new();
        if !self.eat(&Tok::RParen) {
            loop {
                let name = self.name("for the parameter")?;
                let ty = self.ty()?;
                params.push(Param { name, ty });
                if self.eat(&Tok::RParen) {
                    break;
                }
                self.expect(Tok::Comma, "between parameters")?;
            }
        }
        let ret = if self.peek() == &Tok::LBrace {
            None
        } else {
            Some(self.ty()?)
        };
        let body = self.block()?;
        Ok(Expr::Lambda(Box::new(Lambda {
            params,
            ret,
            body: Arc::new(body),
            captures: Vec::new(),
            pos,
        })))
    }

    /// A `$"..."` string: each hole's tokens are parsed as an expression.
    fn interp(&mut self, parts: Vec<InterpPart>, pos: Pos) -> PResult<Expr> {
        let mut out = Vec::new();
        for part in parts {
            match part {
                InterpPart::Text(text) => out.push(InterpExpr::Text(text)),
                InterpPart::Hole {
                    tokens,
                    width,
                    format,
                    pos: hole_pos,
                } => {
                    let mut sub = Parser { tokens, i: 0 };
                    let expr = sub.expr()?;
                    if sub.peek() != &Tok::Eof {
                        return Err(sub.error(
                            "expected `}`, `,` or `:` after the expression in `{...}`".into(),
                        ));
                    }
                    let format = match format {
                        None => None,
                        Some(f) => {
                            let (c, _) = crate::format::hole_format(&f, width)
                                .map_err(|msg| ParseError { msg, pos: hole_pos })?;
                            Some((f, c))
                        }
                    };
                    out.push(InterpExpr::Hole {
                        expr,
                        width,
                        format,
                    });
                }
            }
        }
        Ok(Expr::Interp(out, pos))
    }

    fn primary(&mut self) -> PResult<Expr> {
        let pos = self.pos();
        let expr = match self.peek().clone() {
            Tok::Int(n) => Expr::Int(n, pos),
            Tok::Float(x) => Expr::Float(x, pos),
            Tok::Char(c) => Expr::Char(c, pos),
            Tok::Str(s) => Expr::Str(Arc::from(s.as_str()), pos),
            Tok::Interp(parts) => {
                self.advance();
                return self.interp(parts, pos);
            }
            Tok::True => Expr::Bool(true, pos),
            Tok::Nil => Expr::Nil(pos),
            Tok::False => Expr::Bool(false, pos),
            Tok::Chan => {
                // `chan(n)` makes a channel; its type comes from the context.
                self.advance();
                return Ok(Expr::Call(self.call("chan".into(), pos)?));
            }
            Tok::Ident(name) if is_capitalized(&name) => {
                self.advance();
                if self.peek() != &Tok::LBrace {
                    return Err(self.error(format!("expected `{{` after the struct name `{name}`")));
                }
                return self.struct_lit(name, pos);
            }
            Tok::Ident(name) => {
                self.advance();
                if self.peek() == &Tok::LParen {
                    return Ok(Expr::Call(self.call(name, pos)?));
                }
                return Ok(Expr::Var { name, pos });
            }
            Tok::LParen => {
                self.advance();
                let inner = self.expr()?;
                if self.peek() != &Tok::Comma {
                    self.expect(Tok::RParen, "to close the parenthesis")?;
                    return Ok(inner);
                }
                let mut items = vec![inner];
                while self.eat(&Tok::Comma) {
                    items.push(self.expr()?);
                }
                self.expect(Tok::RParen, "to close the tuple")?;
                return Ok(Expr::Tuple { items, pos });
            }
            Tok::LBracket => {
                self.advance();
                let items = self.items(Tok::RBracket, "to close the list")?;
                return Ok(Expr::List { items, pos });
            }
            Tok::LBrace => return self.set_or_dict(pos),
            Tok::Func => return self.lambda(pos),
            _ => return Err(self.error("expected an expression".into())),
        };
        self.advance();
        Ok(expr)
    }

    /// Expressions separated by commas, up to `close` (a trailing comma is
    /// fine).
    fn items(&mut self, close: Tok, context: &str) -> PResult<Vec<Expr>> {
        let mut items = Vec::new();
        while !self.eat(&close) {
            items.push(self.expr()?);
            if !self.eat(&Tok::Comma) {
                self.expect(close, context)?;
                break;
            }
        }
        Ok(items)
    }

    /// `{a, b}` is a set, `{k: v, ...}` a dict, and `{}` an empty dict
    /// (or set, where the context wants one).
    fn set_or_dict(&mut self, pos: Pos) -> PResult<Expr> {
        self.expect(Tok::LBrace, "")?;
        if self.eat(&Tok::RBrace) {
            return Ok(Expr::Dict {
                entries: Vec::new(),
                pos,
            });
        }
        let first = self.expr()?;
        if !self.eat(&Tok::Colon) {
            let mut items = vec![first];
            if self.eat(&Tok::Comma) {
                items.extend(self.items(Tok::RBrace, "to close the set")?);
            } else {
                self.expect(Tok::RBrace, "to close the set")?;
            }
            return Ok(Expr::Set { items, pos });
        }
        let mut entries = vec![(first, self.expr()?)];
        while self.eat(&Tok::Comma) {
            if self.peek() == &Tok::RBrace {
                break;
            }
            let key = self.expr()?;
            self.expect(Tok::Colon, "between the key and the value")?;
            entries.push((key, self.expr()?));
        }
        self.expect(Tok::RBrace, "to close the dict")?;
        Ok(Expr::Dict { entries, pos })
    }

    fn struct_lit(&mut self, name: String, pos: Pos) -> PResult<Expr> {
        self.expect(Tok::LBrace, "")?;
        let mut fields = Vec::new();
        while !self.eat(&Tok::RBrace) {
            let field = self.name("for the field")?;
            self.expect(Tok::Colon, "after the field name")?;
            fields.push((field, self.expr()?));
            if !self.eat(&Tok::Comma) {
                self.expect(Tok::RBrace, "to close the struct value")?;
                break;
            }
        }
        Ok(Expr::StructLit { name, fields, pos })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(src: &str) -> Vec<Stmt> {
        let program = parse(&format!("func main() {{ {src} }}")).unwrap();
        program.functions.into_iter().next().unwrap().body
    }

    #[test]
    fn precedence_of_arithmetic() {
        let stmts = body("int x = 1 + 2 * 3;");
        let Stmt::Decl {
            value:
                Some(Expr::Binary {
                    op: BinaryOp::Add,
                    right,
                    ..
                }),
            ..
        } = &stmts[0]
        else {
            panic!("{stmts:?}")
        };
        assert!(matches!(
            **right,
            Expr::Binary {
                op: BinaryOp::Mul,
                ..
            }
        ));
    }

    #[test]
    fn c_style_declarations_of_every_type() {
        let stmts = body(
            "int a = 1; bool b; string s = \"x\"; chan int c = chan(0); Point p = Point{x: 1};",
        );
        let types: Vec<String> = stmts
            .iter()
            .map(|s| match s {
                Stmt::Decl { ty, .. } => ty.to_string(),
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(types, ["int", "bool", "string", "chan int", "Point"]);
    }

    #[test]
    fn go_style_functions_with_return_types() {
        let program =
            parse("func add(a int, b int) int { return a + b; } func main() { return; }").unwrap();
        let add = &program.functions[0];
        assert_eq!(
            add.params.iter().map(|p| p.ty.clone()).collect::<Vec<_>>(),
            [Type::Int, Type::Int]
        );
        assert_eq!(add.ret, Some(Type::Int));
        assert_eq!(program.functions[1].ret, None);
    }

    #[test]
    fn structs_fields_and_assignment() {
        let program =
            parse("struct Point { int x; int y; } func main() { Point p; p.x = p.y + 1; return; }")
                .unwrap();
        assert_eq!(
            program.structs[0].fields,
            [("x".into(), Type::Int), ("y".into(), Type::Int)]
        );
        let Stmt::Assign {
            target,
            value: Expr::Binary { left, .. },
            ..
        } = &program.functions[0].body[1]
        else {
            panic!()
        };
        assert_eq!(target.path, [Step::Field("x".into())]);
        assert!(matches!(**left, Expr::Field { .. }));
    }

    #[test]
    fn spin_send_receive_yield() {
        let stmts = body("spin worker(1, \"a\"); c <- 1 + 2; int v = <-c; yield;");
        assert!(
            matches!(&stmts[0], Stmt::Spin { call } if call.name == "worker" && call.args.len() == 2)
        );
        assert!(matches!(
            &stmts[1],
            Stmt::Send {
                value: Expr::Binary {
                    op: BinaryOp::Add,
                    ..
                },
                ..
            }
        ));
        assert!(matches!(
            &stmts[2],
            Stmt::Decl {
                value: Some(Expr::Recv { .. }),
                ..
            }
        ));
        assert!(matches!(&stmts[3], Stmt::Yield { .. }));
    }

    #[test]
    fn capital_letters_only_for_struct_names() {
        let err = parse("struct point { int x; }").unwrap_err();
        assert!(
            err.msg.contains("struct names start with a capital letter"),
            "{err}"
        );
        let err = parse("func Main() { return; }").unwrap_err();
        assert!(err.msg.contains("only struct names do"), "{err}");
        let err = parse("func main() { int Count = 1; return; }").unwrap_err();
        assert!(err.msg.contains("only struct names do"), "{err}");
    }

    #[test]
    fn errors_point_at_the_problem() {
        let err = parse("func main() {\n  int x = ;\n}").unwrap_err();
        assert_eq!(err.pos, Pos { line: 2, col: 11 });
        assert!(err.msg.contains("expected an expression"), "{err}");
        let err = parse("func main() { spin 1; }").unwrap_err();
        assert!(err.msg.contains("function call after `spin`"), "{err}");
        assert!(parse("func main() { print(1) }").is_err());
        assert!(parse("let x = 1;").is_err());
    }

    #[test]
    fn for_headers_with_and_without_parts() {
        let stmts = body("for (int i = 0; i < 3; i = i + 1) { break; } for (;;) { continue; }");
        let Stmt::For {
            init: Some(init),
            cond: Some(_),
            step: Some(step),
            body,
        } = &stmts[0]
        else {
            panic!("{:?}", stmts[0]);
        };
        assert!(matches!(**init, Stmt::Decl { .. }));
        assert!(matches!(**step, Stmt::Assign { .. }));
        assert!(matches!(body[0], Stmt::Break { .. }));
        assert!(matches!(
            &stmts[1],
            Stmt::For {
                init: None,
                cond: None,
                step: None,
                ..
            }
        ));
        let err = parse("func main() { for (;; int j = 0) {} }").unwrap_err();
        assert_eq!(err.msg, "the last part of `for` cannot declare a variable");
        let err = parse("func main() { for (int i = 0) {} }").unwrap_err();
        assert_eq!(
            err.msg,
            "expected `;` after the first part of `for`, found `)`"
        );
    }

    #[test]
    fn try_catch_and_optional_types() {
        let stmts = body("try { throw 1; } catch (int i) { throw; } catch (...) { }");
        let Stmt::Try { catches, .. } = &stmts[0] else {
            panic!("not a try: {stmts:?}")
        };
        assert_eq!(catches.len(), 2);
        assert_eq!(catches[0].ty, Some(Type::Int));
        assert_eq!(catches[0].name.as_deref(), Some("i"));
        assert_eq!(catches[1].ty, None);

        let stmts = body("int? x = nil;");
        let Stmt::Decl { ty, value, .. } = &stmts[0] else {
            panic!("not a declaration: {stmts:?}")
        };
        assert_eq!(*ty, Type::Optional(Box::new(Type::Int)));
        assert!(matches!(value, Some(Expr::Nil(_))));

        assert!(parse("func main() { try { } }").is_err());
        assert!(parse("func main() { int?? x; }").is_err());
    }

    #[test]
    fn collection_types_literals_and_for_in() {
        let stmts =
            body("dict string list int d = {\"a\": [1, 2]}; set int s = {1, 2,}; d[\"a\"][0] = 3;");
        let Stmt::Decl { ty, .. } = &stmts[0] else {
            panic!("not a declaration: {stmts:?}")
        };
        assert_eq!(
            *ty,
            Type::Dict(
                Box::new(Type::Str),
                Box::new(Type::List(Box::new(Type::Int)))
            )
        );
        assert!(
            matches!(&stmts[1], Stmt::Decl { value: Some(Expr::Set { items, .. }), .. } if items.len() == 2)
        );
        let Stmt::Assign { target, .. } = &stmts[2] else {
            panic!("not an assignment: {stmts:?}")
        };
        assert_eq!(target.path.len(), 2);

        let stmts = body("for ((int, int) p in ps) { }");
        assert!(matches!(&stmts[0], Stmt::ForIn { name, .. } if name == "p"));
        assert!(parse("func main() { f() = 1; }").is_err());
    }
}
