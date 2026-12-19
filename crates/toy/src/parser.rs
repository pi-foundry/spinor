//! Tokens to a syntax tree, by recursive descent. Pure.
//!
//! Grammar (lowest precedence first):
//!
//! ```text
//! program  = function*
//! function = "fn" NAME "(" names? ")" block
//! block    = "{" stmt* "}"
//! stmt     = "let" NAME "=" expr ";" | NAME "=" expr ";"
//!          | "if" "(" expr ")" block ("else" (block | if))?
//!          | "while" "(" expr ")" block | "return" expr? ";"
//!          | "spin" call ";" | "yield" ";" | block
//!          | expr "<-" expr ";" | expr ";"
//! expr     = or;  or = and ("||" and)*;  and = cmp_eq ("&&" cmp_eq)*
//! cmp_eq   = cmp (("==" | "!=") cmp)*;  cmp = sum (("<" | "<=" | ">" | ">=") sum)*
//! sum      = term (("+" | "-") term)*;  term = unary (("*" | "/" | "%") unary)*
//! unary    = ("!" | "-" | "<-") unary | primary
//! primary  = INT | STRING | "true" | "false" | "nil" | NAME | call | "(" expr ")"
//! call     = NAME "(" exprs? ")"
//! ```

use std::fmt;
use std::rc::Rc;

use crate::ast::*;
use crate::lexer::{LexError, Pos, Tok, Token, lex};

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

/// Parse a whole program.
pub fn parse(src: &str) -> Result<Program, ParseError> {
    let tokens = lex(src)?;
    let mut parser = Parser { tokens, i: 0 };
    let mut functions = Vec::new();
    while parser.peek() != &Tok::Eof {
        functions.push(parser.function()?);
    }
    Ok(Program { functions })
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

    fn name(&mut self, context: &str) -> PResult<String> {
        match self.peek().clone() {
            Tok::Ident(name) => {
                self.advance();
                Ok(name)
            }
            _ => Err(self.error(format!("expected a name {context}"))),
        }
    }

    fn function(&mut self) -> PResult<Function> {
        let pos = self.expect(Tok::Fn, "to start a function")?;
        let name = self.name("after `fn`")?;
        self.expect(Tok::LParen, "after the function name")?;
        let mut params = Vec::new();
        if !self.eat(&Tok::RParen) {
            loop {
                params.push(self.name("for a parameter")?);
                if self.eat(&Tok::RParen) {
                    break;
                }
                self.expect(Tok::Comma, "between parameters")?;
            }
        }
        let body = self.block()?;
        Ok(Function {
            name,
            params,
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
            Tok::Let => {
                self.advance();
                let name = self.name("after `let`")?;
                self.expect(Tok::Assign, "after the variable name")?;
                let value = self.expr()?;
                self.expect(Tok::Semi, "after `let`")?;
                Ok(Stmt::Let { name, value, pos })
            }
            Tok::Ident(name) if self.peek_at(1) == &Tok::Assign => {
                self.advance();
                self.advance();
                let value = self.expr()?;
                self.expect(Tok::Semi, "after the assignment")?;
                Ok(Stmt::Assign { name, value, pos })
            }
            Tok::If => self.if_stmt(),
            Tok::While => {
                self.advance();
                self.expect(Tok::LParen, "after `while`")?;
                let cond = self.expr()?;
                self.expect(Tok::RParen, "after the condition")?;
                let body = self.block()?;
                Ok(Stmt::While { cond, body })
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
                let expr = self.expr()?;
                if self.peek() == &Tok::Arrow {
                    let arrow = self.pos();
                    self.advance();
                    let value = self.expr()?;
                    self.expect(Tok::Semi, "after the send")?;
                    return Ok(Stmt::Send {
                        chan: expr,
                        value,
                        pos: arrow,
                    });
                }
                self.expect(Tok::Semi, "after the expression")?;
                Ok(Stmt::Expr(expr))
            }
        }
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
                args.push(self.expr()?);
                if self.eat(&Tok::RParen) {
                    break;
                }
                self.expect(Tok::Comma, "between arguments")?;
            }
        }
        Ok(Call { name, args, pos })
    }

    fn expr(&mut self) -> PResult<Expr> {
        self.binary(0)
    }

    /// Precedence climbing over the binary operator levels.
    fn binary(&mut self, level: usize) -> PResult<Expr> {
        const LEVELS: &[&[(Tok, BinaryOp)]] = &[
            &[(Tok::OrOr, BinaryOp::Or)],
            &[(Tok::AndAnd, BinaryOp::And)],
            &[(Tok::Eq, BinaryOp::Eq), (Tok::Ne, BinaryOp::Ne)],
            &[
                (Tok::Lt, BinaryOp::Lt),
                (Tok::Le, BinaryOp::Le),
                (Tok::Gt, BinaryOp::Gt),
                (Tok::Ge, BinaryOp::Ge),
            ],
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
            Tok::Arrow => UnaryOp::Recv,
            _ => return self.primary(),
        };
        self.advance();
        let expr = self.unary()?;
        Ok(Expr::Unary {
            op,
            expr: Box::new(expr),
            pos,
        })
    }

    fn primary(&mut self) -> PResult<Expr> {
        let pos = self.pos();
        let expr = match self.peek().clone() {
            Tok::Int(n) => Expr::Int(n),
            Tok::Str(s) => Expr::Str(Rc::from(s.as_str())),
            Tok::True => Expr::Bool(true),
            Tok::False => Expr::Bool(false),
            Tok::Nil => Expr::Nil,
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
                self.expect(Tok::RParen, "to close the parenthesis")?;
                return Ok(inner);
            }
            _ => return Err(self.error("expected an expression".into())),
        };
        self.advance();
        Ok(expr)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(src: &str) -> Vec<Stmt> {
        let program = parse(&format!("fn main() {{ {src} }}")).unwrap();
        program.functions.into_iter().next().unwrap().body
    }

    fn int(n: i64) -> Box<Expr> {
        Box::new(Expr::Int(n))
    }

    #[test]
    fn precedence_of_arithmetic() {
        let stmts = body("1 + 2 * 3;");
        let Stmt::Expr(Expr::Binary {
            op: BinaryOp::Add,
            left,
            right,
            ..
        }) = &stmts[0]
        else {
            panic!("{stmts:?}")
        };
        assert_eq!(left, &int(1));
        assert!(matches!(
            **right,
            Expr::Binary {
                op: BinaryOp::Mul,
                ..
            }
        ));
    }

    #[test]
    fn spin_send_receive_yield() {
        let stmts = body("spin worker(1, \"a\"); c <- 1 + 2; let v = <-c; yield;");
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
            Stmt::Let {
                value: Expr::Unary {
                    op: UnaryOp::Recv,
                    ..
                },
                ..
            }
        ));
        assert!(matches!(&stmts[3], Stmt::Yield { .. }));
    }

    #[test]
    fn else_if_chains() {
        let stmts = body("if (a) { } else if (b) { } else { x = 1; }");
        let Stmt::If {
            otherwise: Some(rest),
            ..
        } = &stmts[0]
        else {
            panic!()
        };
        assert!(matches!(
            &rest[0],
            Stmt::If {
                otherwise: Some(_),
                ..
            }
        ));
    }

    #[test]
    fn functions_with_parameters() {
        let program =
            parse("fn add(a, b) { return a + b; } fn main() { print(add(1, 2)); }").unwrap();
        assert_eq!(program.functions[0].params, ["a", "b"]);
        assert_eq!(program.functions[1].name, "main");
    }

    #[test]
    fn errors_point_at_the_problem() {
        let err = parse("fn main() {\n  let x = ;\n}").unwrap_err();
        assert_eq!(err.pos, Pos { line: 2, col: 11 });
        assert!(err.msg.contains("expected an expression"), "{err}");
        let err = parse("fn main() { spin 1; }").unwrap_err();
        assert!(err.msg.contains("function call after `spin`"), "{err}");
        assert!(parse("fn main() { print(1) }").is_err());
    }
}
