//! Source text to tokens. Pure: no I/O, no spinor.

use std::fmt;

/// A position in the source, counted from 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Pos {
    pub line: u32,
    pub col: u32,
}

impl fmt::Display for Pos {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.line, self.col)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tok {
    Int(i64),
    Str(String),
    Ident(String),
    // Keywords (all lowercase)
    Func,
    Struct,
    If,
    Else,
    While,
    For,
    Break,
    Continue,
    Return,
    Spin,
    Yield,
    True,
    False,
    // Type keywords
    IntType,
    BoolType,
    StringType,
    Chan,
    // Punctuation
    LParen,
    RParen,
    LBrace,
    RBrace,
    Comma,
    Semi,
    Dot,
    Colon,
    Assign,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Bang,
    AndAnd,
    OrOr,
    /// `<-`: send (`c <- v;`) or receive (`<-c`), as in Go.
    Arrow,
    Eof,
}

impl fmt::Display for Tok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Tok::Int(n) => return write!(f, "number {n}"),
            Tok::Str(_) => "string",
            Tok::Ident(name) => return write!(f, "name `{name}`"),
            Tok::Func => "`func`",
            Tok::Struct => "`struct`",
            Tok::If => "`if`",
            Tok::Else => "`else`",
            Tok::While => "`while`",
            Tok::For => "`for`",
            Tok::Break => "`break`",
            Tok::Continue => "`continue`",
            Tok::Return => "`return`",
            Tok::Spin => "`spin`",
            Tok::Yield => "`yield`",
            Tok::True => "`true`",
            Tok::False => "`false`",
            Tok::IntType => "`int`",
            Tok::BoolType => "`bool`",
            Tok::StringType => "`string`",
            Tok::Chan => "`chan`",
            Tok::Dot => "`.`",
            Tok::Colon => "`:`",
            Tok::LParen => "`(`",
            Tok::RParen => "`)`",
            Tok::LBrace => "`{`",
            Tok::RBrace => "`}`",
            Tok::Comma => "`,`",
            Tok::Semi => "`;`",
            Tok::Assign => "`=`",
            Tok::Eq => "`==`",
            Tok::Ne => "`!=`",
            Tok::Lt => "`<`",
            Tok::Le => "`<=`",
            Tok::Gt => "`>`",
            Tok::Ge => "`>=`",
            Tok::Plus => "`+`",
            Tok::Minus => "`-`",
            Tok::Star => "`*`",
            Tok::Slash => "`/`",
            Tok::Percent => "`%`",
            Tok::Bang => "`!`",
            Tok::AndAnd => "`&&`",
            Tok::OrOr => "`||`",
            Tok::Arrow => "`<-`",
            Tok::Eof => "end of file",
        };
        f.write_str(s)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub tok: Tok,
    pub pos: Pos,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LexError {
    pub msg: String,
    pub pos: Pos,
}

impl fmt::Display for LexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.pos, self.msg)
    }
}

/// Split `src` into tokens, ending with [`Tok::Eof`].
///
/// Like Go, `<-` is always one token: write `a < -1`, not `a<-1`.
pub fn lex(src: &str) -> Result<Vec<Token>, LexError> {
    let mut lexer = Lexer {
        chars: src.chars().collect(),
        i: 0,
        line: 1,
        col: 1,
    };
    let mut out = Vec::new();
    loop {
        lexer.skip_space_and_comments()?;
        let pos = lexer.pos();
        let Some(c) = lexer.peek() else {
            out.push(Token { tok: Tok::Eof, pos });
            return Ok(out);
        };
        let tok = if c.is_ascii_digit() {
            lexer.number(pos)?
        } else if c.is_alphabetic() || c == '_' {
            lexer.word()
        } else if c == '"' {
            lexer.string(pos)?
        } else {
            lexer.punct(pos)?
        };
        out.push(Token { tok, pos });
    }
}

struct Lexer {
    chars: Vec<char>,
    i: usize,
    line: u32,
    col: u32,
}

impl Lexer {
    fn pos(&self) -> Pos {
        Pos {
            line: self.line,
            col: self.col,
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.i).copied()
    }

    fn peek2(&self) -> Option<char> {
        self.chars.get(self.i + 1).copied()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.i += 1;
        if c == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(c)
    }

    fn skip_space_and_comments(&mut self) -> Result<(), LexError> {
        loop {
            match (self.peek(), self.peek2()) {
                (Some(c), _) if c.is_whitespace() => {
                    self.bump();
                }
                (Some('/'), Some('/')) => {
                    while self.peek().is_some_and(|c| c != '\n') {
                        self.bump();
                    }
                }
                (Some('/'), Some('*')) => {
                    let pos = self.pos();
                    self.bump();
                    self.bump();
                    loop {
                        match (self.peek(), self.peek2()) {
                            (Some('*'), Some('/')) => {
                                self.bump();
                                self.bump();
                                break;
                            }
                            (Some(_), _) => {
                                self.bump();
                            }
                            (None, _) => {
                                return Err(LexError {
                                    msg: "unclosed comment".into(),
                                    pos,
                                });
                            }
                        }
                    }
                }
                _ => return Ok(()),
            }
        }
    }

    fn number(&mut self, pos: Pos) -> Result<Tok, LexError> {
        let mut text = String::new();
        while let Some(c) = self.peek().filter(|c| c.is_ascii_digit() || *c == '_') {
            if c != '_' {
                text.push(c);
            }
            self.bump();
        }
        if self.peek().is_some_and(|c| c.is_alphabetic()) {
            return Err(LexError {
                msg: "letters right after a number".into(),
                pos,
            });
        }
        text.parse().map(Tok::Int).map_err(|_| LexError {
            msg: format!("number too large: {text}"),
            pos,
        })
    }

    fn word(&mut self) -> Tok {
        let mut text = String::new();
        while let Some(c) = self.peek().filter(|c| c.is_alphanumeric() || *c == '_') {
            text.push(c);
            self.bump();
        }
        match text.as_str() {
            "func" => Tok::Func,
            "struct" => Tok::Struct,
            "if" => Tok::If,
            "else" => Tok::Else,
            "while" => Tok::While,
            "for" => Tok::For,
            "break" => Tok::Break,
            "continue" => Tok::Continue,
            "return" => Tok::Return,
            "spin" => Tok::Spin,
            "yield" => Tok::Yield,
            "true" => Tok::True,
            "false" => Tok::False,
            "int" => Tok::IntType,
            "bool" => Tok::BoolType,
            "string" => Tok::StringType,
            "chan" => Tok::Chan,
            _ => Tok::Ident(text),
        }
    }

    fn string(&mut self, pos: Pos) -> Result<Tok, LexError> {
        self.bump(); // opening quote
        let mut text = String::new();
        loop {
            match self.bump() {
                None | Some('\n') => {
                    return Err(LexError {
                        msg: "unclosed string".into(),
                        pos,
                    });
                }
                Some('"') => return Ok(Tok::Str(text)),
                Some('\\') => {
                    let esc_pos = self.pos();
                    match self.bump() {
                        Some('n') => text.push('\n'),
                        Some('t') => text.push('\t'),
                        Some('\\') => text.push('\\'),
                        Some('"') => text.push('"'),
                        other => {
                            let shown = other.map(String::from).unwrap_or_default();
                            return Err(LexError {
                                msg: format!("unknown escape `\\{shown}`"),
                                pos: esc_pos,
                            });
                        }
                    }
                }
                Some(c) => text.push(c),
            }
        }
    }

    fn punct(&mut self, pos: Pos) -> Result<Tok, LexError> {
        let c = self.bump().unwrap_or_default();
        let next = self.peek();
        let two = |lexer: &mut Lexer, tok| {
            lexer.bump();
            tok
        };
        let tok = match (c, next) {
            ('<', Some('-')) => two(self, Tok::Arrow),
            ('<', Some('=')) => two(self, Tok::Le),
            ('>', Some('=')) => two(self, Tok::Ge),
            ('=', Some('=')) => two(self, Tok::Eq),
            ('!', Some('=')) => two(self, Tok::Ne),
            ('&', Some('&')) => two(self, Tok::AndAnd),
            ('|', Some('|')) => two(self, Tok::OrOr),
            ('(', _) => Tok::LParen,
            (')', _) => Tok::RParen,
            ('{', _) => Tok::LBrace,
            ('}', _) => Tok::RBrace,
            (',', _) => Tok::Comma,
            (';', _) => Tok::Semi,
            ('.', _) => Tok::Dot,
            (':', _) => Tok::Colon,
            ('=', _) => Tok::Assign,
            ('<', _) => Tok::Lt,
            ('>', _) => Tok::Gt,
            ('+', _) => Tok::Plus,
            ('-', _) => Tok::Minus,
            ('*', _) => Tok::Star,
            ('/', _) => Tok::Slash,
            ('%', _) => Tok::Percent,
            ('!', _) => Tok::Bang,
            _ => {
                return Err(LexError {
                    msg: format!("unexpected character `{c}`"),
                    pos,
                });
            }
        };
        Ok(tok)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toks(src: &str) -> Vec<Tok> {
        lex(src).unwrap().into_iter().map(|t| t.tok).collect()
    }

    #[test]
    fn keywords_names_and_numbers() {
        assert_eq!(
            toks("func spin yield int chan main 1_000"),
            [
                Tok::Func,
                Tok::Spin,
                Tok::Yield,
                Tok::IntType,
                Tok::Chan,
                Tok::Ident("main".into()),
                Tok::Int(1000),
                Tok::Eof
            ]
        );
    }

    #[test]
    fn arrow_is_one_token_like_go() {
        assert_eq!(
            toks("c <- 1"),
            [Tok::Ident("c".into()), Tok::Arrow, Tok::Int(1), Tok::Eof]
        );
        assert_eq!(
            toks("a < -1"),
            [
                Tok::Ident("a".into()),
                Tok::Lt,
                Tok::Minus,
                Tok::Int(1),
                Tok::Eof
            ]
        );
    }

    #[test]
    fn strings_with_escapes() {
        assert_eq!(
            toks(r#""a\n\"b\"""#),
            [Tok::Str("a\n\"b\"".into()), Tok::Eof]
        );
    }

    #[test]
    fn comments_are_skipped_and_positions_counted() {
        let tokens = lex("// one\n/* two\n */  x").unwrap();
        assert_eq!(tokens[0].tok, Tok::Ident("x".into()));
        assert_eq!(tokens[0].pos, Pos { line: 3, col: 6 });
    }

    #[test]
    fn errors_have_positions() {
        let err = lex("string s = \"open").unwrap_err();
        assert_eq!(err.pos, Pos { line: 1, col: 12 });
        assert!(lex("a # b").is_err());
        assert!(lex("12ab").is_err());
    }
}
