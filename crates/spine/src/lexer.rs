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

#[derive(Debug, Clone, PartialEq)]
pub enum Tok {
    Int(i64),
    Float(f64),
    Char(char),
    Str(String),
    /// `$"..."`: text and holes, in order.
    Interp(Vec<InterpPart>),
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
    Try,
    Catch,
    Throw,
    Nil,
    Spin,
    Yield,
    True,
    False,
    // Type keywords
    IntType,
    FloatType,
    CharType,
    BoolType,
    StringType,
    Chan,
    List,
    Dict,
    Set,
    /// `in` in `for (int x in xs)`.
    In,
    // Punctuation
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Comma,
    Semi,
    Dot,
    Colon,
    Question,
    /// `...` in `catch (...)`.
    Ellipsis,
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
    Amp,
    Pipe,
    Caret,
    Tilde,
    Shl,
    Shr,
    AndAnd,
    OrOr,
    /// `<-`: send (`c <- v;`) or receive (`<-c`), as in Go.
    Arrow,
    Eof,
}

/// Every reserved word and its token. Editors and highlighters list the
/// same words in `syntax/spine.tokens.json`; a test keeps the two in step.
pub const KEYWORDS: &[(&str, Tok)] = &[
    ("func", Tok::Func),
    ("struct", Tok::Struct),
    ("if", Tok::If),
    ("else", Tok::Else),
    ("while", Tok::While),
    ("for", Tok::For),
    ("in", Tok::In),
    ("break", Tok::Break),
    ("continue", Tok::Continue),
    ("return", Tok::Return),
    ("try", Tok::Try),
    ("catch", Tok::Catch),
    ("throw", Tok::Throw),
    ("spin", Tok::Spin),
    ("yield", Tok::Yield),
    ("nil", Tok::Nil),
    ("true", Tok::True),
    ("false", Tok::False),
    ("int", Tok::IntType),
    ("float", Tok::FloatType),
    ("char", Tok::CharType),
    ("bool", Tok::BoolType),
    ("string", Tok::StringType),
    ("chan", Tok::Chan),
    ("list", Tok::List),
    ("dict", Tok::Dict),
    ("set", Tok::Set),
];

impl fmt::Display for Tok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Tok::Int(n) => return write!(f, "number {n}"),
            Tok::Float(x) => return write!(f, "number {x:?}"),
            Tok::Char(c) => return write!(f, "character {c:?}"),
            Tok::Str(_) => "string",
            Tok::Interp(_) => "interpolated string",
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
            Tok::Try => "`try`",
            Tok::Catch => "`catch`",
            Tok::Throw => "`throw`",
            Tok::Nil => "`nil`",
            Tok::Spin => "`spin`",
            Tok::Yield => "`yield`",
            Tok::True => "`true`",
            Tok::False => "`false`",
            Tok::IntType => "`int`",
            Tok::FloatType => "`float`",
            Tok::CharType => "`char`",
            Tok::BoolType => "`bool`",
            Tok::StringType => "`string`",
            Tok::Chan => "`chan`",
            Tok::List => "`list`",
            Tok::Dict => "`dict`",
            Tok::Set => "`set`",
            Tok::In => "`in`",
            Tok::LBracket => "`[`",
            Tok::RBracket => "`]`",
            Tok::Dot => "`.`",
            Tok::Colon => "`:`",
            Tok::Question => "`?`",
            Tok::Ellipsis => "`...`",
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
            Tok::Amp => "`&`",
            Tok::Pipe => "`|`",
            Tok::Caret => "`^`",
            Tok::Tilde => "`~`",
            Tok::Shl => "`<<`",
            Tok::Shr => "`>>`",
            Tok::AndAnd => "`&&`",
            Tok::OrOr => "`||`",
            Tok::Arrow => "`<-`",
            Tok::Eof => "end of file",
        };
        f.write_str(s)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub tok: Tok,
    pub pos: Pos,
}

/// A piece of a `$"..."` string.
#[derive(Debug, Clone, PartialEq)]
pub enum InterpPart {
    Text(String),
    /// `{expr}`, `{expr,width}`, `{expr:format}` or `{expr,width:format}`.
    /// The tokens of `expr` end with [`Tok::Eof`] at the closing brace.
    Hole {
        tokens: Vec<Token>,
        width: Option<i64>,
        format: Option<String>,
        pos: Pos,
    },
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
        let after_dot = out.last().is_some_and(|t: &Token| t.tok == Tok::Dot);
        let token = lexer.token(after_dot)?;
        let end = token.tok == Tok::Eof;
        out.push(token);
        if end {
            return Ok(out);
        }
    }
}

struct Lexer {
    chars: Vec<char>,
    i: usize,
    line: u32,
    col: u32,
}

impl Lexer {
    /// The next token, after any spaces and comments.
    fn token(&mut self, after_dot: bool) -> Result<Token, LexError> {
        self.skip_space_and_comments()?;
        let pos = self.pos();
        let Some(c) = self.peek() else {
            return Ok(Token { tok: Tok::Eof, pos });
        };
        let tok = if c.is_ascii_digit() && after_dot {
            // `t.0.1` reads tuple parts, not the number 0.1.
            let digits = self.digits(|c| c.is_ascii_digit());
            digits.parse().map(Tok::Int).map_err(|_| LexError {
                msg: format!("number too large: {digits}"),
                pos,
            })?
        } else if c.is_ascii_digit() {
            self.number(pos)?
        } else if c.is_alphabetic() || c == '_' {
            self.word()
        } else if c == '"' {
            self.string(pos)?
        } else if c == '$' && self.peek2() == Some('"') {
            self.interp(pos)?
        } else if c == '\'' {
            self.char_lit(pos)?
        } else {
            self.punct(pos)?
        };
        Ok(Token { tok, pos })
    }

    /// `$"Hi {name}, you have {n,4:D2} points {{really}}"`, as in C#.
    fn interp(&mut self, pos: Pos) -> Result<Tok, LexError> {
        self.bump(); // `$`
        self.bump(); // opening quote
        let mut parts = Vec::new();
        let mut text = String::new();
        loop {
            let here = self.pos();
            match self.peek() {
                None | Some('\n') => {
                    return Err(LexError {
                        msg: "unclosed string".into(),
                        pos,
                    });
                }
                Some('"') => {
                    self.bump();
                    if !text.is_empty() {
                        parts.push(InterpPart::Text(text));
                    }
                    return Ok(Tok::Interp(parts));
                }
                Some('{') if self.peek2() == Some('{') => {
                    self.bump();
                    self.bump();
                    text.push('{');
                }
                Some('}') if self.peek2() == Some('}') => {
                    self.bump();
                    self.bump();
                    text.push('}');
                }
                Some('}') => {
                    return Err(LexError {
                        msg: "a lone `}` in a `$` string (write `}}` for a brace)".into(),
                        pos: here,
                    });
                }
                Some('{') => {
                    self.bump();
                    if !text.is_empty() {
                        parts.push(InterpPart::Text(std::mem::take(&mut text)));
                    }
                    parts.push(self.hole(here)?);
                }
                Some('\\') => {
                    self.bump();
                    text.push(self.escape()?);
                }
                Some(c) => {
                    self.bump();
                    text.push(c);
                }
            }
        }
    }

    /// The inside of a hole, after its `{`.
    fn hole(&mut self, pos: Pos) -> Result<InterpPart, LexError> {
        let mut tokens = Vec::new();
        let mut depth = 0usize;
        loop {
            let after_dot = tokens.last().is_some_and(|t: &Token| t.tok == Tok::Dot);
            // Stop on the brace, comma or colon that ends the expression.
            self.skip_space_and_comments()?;
            if depth == 0 && matches!(self.peek(), Some('}' | ',' | ':')) {
                break;
            }
            let token = self.token(after_dot)?;
            match token.tok {
                Tok::Eof => {
                    return Err(LexError {
                        msg: "a `{` in a `$` string needs its `}`".into(),
                        pos,
                    });
                }
                Tok::LParen | Tok::LBracket | Tok::LBrace => depth += 1,
                Tok::RParen | Tok::RBracket | Tok::RBrace => depth = depth.saturating_sub(1),
                _ => {}
            }
            tokens.push(token);
        }
        if tokens.is_empty() {
            return Err(LexError {
                msg: "an empty `{}` in a `$` string (write `{{` for a brace)".into(),
                pos,
            });
        }
        let mut width = None;
        if self.peek() == Some(',') {
            self.bump();
            self.skip_space_and_comments()?;
            let at = self.pos();
            let negative = self.peek() == Some('-');
            if negative {
                self.bump();
            }
            let digits = self.digits(|c| c.is_ascii_digit());
            let n: i64 = digits.parse().map_err(|_| LexError {
                msg: "a width after `,` in a `$` string: a whole number, such as `8` or `-8`"
                    .into(),
                pos: at,
            })?;
            width = Some(if negative { -n } else { n });
            self.skip_space_and_comments()?;
        }
        let mut format = None;
        if self.peek() == Some(':') {
            self.bump();
            let mut f = String::new();
            while let Some(c) = self.peek().filter(|c| *c != '}' && *c != '"' && *c != '\n') {
                f.push(c);
                self.bump();
            }
            format = Some(f);
        }
        let end = self.pos();
        if self.peek() != Some('}') {
            return Err(LexError {
                msg: "expected `}` to close the `{` in a `$` string".into(),
                pos: end,
            });
        }
        self.bump();
        tokens.push(Token {
            tok: Tok::Eof,
            pos: end,
        });
        Ok(InterpPart::Hole {
            tokens,
            width,
            format,
            pos,
        })
    }

    /// The character after a `\` in a string.
    fn escape(&mut self) -> Result<char, LexError> {
        let esc_pos = self.pos();
        match self.bump() {
            Some('n') => Ok('\n'),
            Some('t') => Ok('\t'),
            Some('r') => Ok('\r'),
            Some('0') => Ok('\0'),
            Some('\\') => Ok('\\'),
            Some('"') => Ok('"'),
            Some('\'') => Ok('\''),
            other => {
                let shown = other.map(String::from).unwrap_or_default();
                Err(LexError {
                    msg: format!("unknown escape `\\{shown}`"),
                    pos: esc_pos,
                })
            }
        }
    }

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

    /// `42`, `1_000`, `0x1F`, `3.25`, `1e-3`, `2.5E10`.
    fn number(&mut self, pos: Pos) -> Result<Tok, LexError> {
        let too_large = |text: &str| LexError {
            msg: format!("number too large: {text}"),
            pos,
        };
        if self.peek() == Some('0') && matches!(self.peek2(), Some('x' | 'X')) {
            self.bump();
            self.bump();
            let digits = self.digits(|c| c.is_ascii_hexdigit());
            if digits.is_empty() {
                return Err(LexError {
                    msg: "`0x` needs hexadecimal digits".into(),
                    pos,
                });
            }
            self.no_letters_after(pos)?;
            return i64::from_str_radix(&digits, 16)
                .map(Tok::Int)
                .map_err(|_| too_large(&format!("0x{digits}")));
        }
        let mut text = self.digits(|c| c.is_ascii_digit());
        let mut float = false;
        if self.peek() == Some('.') && self.peek2().is_some_and(|c| c.is_ascii_digit()) {
            self.bump();
            text.push('.');
            text.push_str(&self.digits(|c| c.is_ascii_digit()));
            float = true;
        }
        if matches!(self.peek(), Some('e' | 'E')) {
            let sign = self.peek2().filter(|c| *c == '+' || *c == '-');
            let digit_at = self.i + 1 + usize::from(sign.is_some());
            if self.chars.get(digit_at).is_some_and(|c| c.is_ascii_digit()) {
                self.bump();
                text.push('e');
                if let Some(sign) = sign {
                    self.bump();
                    text.push(sign);
                }
                text.push_str(&self.digits(|c| c.is_ascii_digit()));
                float = true;
            }
        }
        self.no_letters_after(pos)?;
        if float {
            text.parse().map(Tok::Float).map_err(|_| too_large(&text))
        } else {
            text.parse().map(Tok::Int).map_err(|_| too_large(&text))
        }
    }

    /// Digits accepted by `ok`, skipping `_` separators.
    fn digits(&mut self, ok: impl Fn(char) -> bool) -> String {
        let mut text = String::new();
        while let Some(c) = self.peek().filter(|c| ok(*c) || *c == '_') {
            if c != '_' {
                text.push(c);
            }
            self.bump();
        }
        text
    }

    fn no_letters_after(&self, pos: Pos) -> Result<(), LexError> {
        if self.peek().is_some_and(|c| c.is_alphabetic() || c == '_') {
            return Err(LexError {
                msg: "letters right after a number".into(),
                pos,
            });
        }
        Ok(())
    }

    /// `'a'`, `'\n'`, `'\''`, `'\0'`.
    fn char_lit(&mut self, pos: Pos) -> Result<Tok, LexError> {
        self.bump(); // opening quote
        let c = match self.bump() {
            Some('\\') => {
                let esc_pos = self.pos();
                match self.bump() {
                    Some('n') => '\n',
                    Some('t') => '\t',
                    Some('r') => '\r',
                    Some('0') => '\0',
                    Some('\\') => '\\',
                    Some('\'') => '\'',
                    Some('"') => '"',
                    other => {
                        let shown = other.map(String::from).unwrap_or_default();
                        return Err(LexError {
                            msg: format!("unknown escape `\\{shown}`"),
                            pos: esc_pos,
                        });
                    }
                }
            }
            Some('\'') | Some('\n') | None => {
                return Err(LexError {
                    msg: "empty character literal".into(),
                    pos,
                });
            }
            Some(c) => c,
        };
        if self.bump() != Some('\'') {
            return Err(LexError {
                msg: "a character literal holds one character, closed by `'`".into(),
                pos,
            });
        }
        Ok(Tok::Char(c))
    }

    fn word(&mut self) -> Tok {
        let mut text = String::new();
        while let Some(c) = self.peek().filter(|c| c.is_alphanumeric() || *c == '_') {
            text.push(c);
            self.bump();
        }
        KEYWORDS
            .iter()
            .find(|(word, _)| *word == text)
            .map_or(Tok::Ident(text), |(_, tok)| tok.clone())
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
                Some('\\') => text.push(self.escape()?),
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
            ('<', Some('<')) => two(self, Tok::Shl),
            ('>', Some('>')) => two(self, Tok::Shr),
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
            ('[', _) => Tok::LBracket,
            (']', _) => Tok::RBracket,
            (',', _) => Tok::Comma,
            (';', _) => Tok::Semi,
            ('.', Some('.')) if self.peek2() == Some('.') => {
                self.bump();
                self.bump();
                Tok::Ellipsis
            }
            ('.', _) => Tok::Dot,
            ('?', _) => Tok::Question,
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
            ('&', _) => Tok::Amp,
            ('|', _) => Tok::Pipe,
            ('^', _) => Tok::Caret,
            ('~', _) => Tok::Tilde,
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
    fn interpolated_strings() {
        let tokens = lex(r#"$"a{{ {x,-4:F2} {f(1, 2)} \"q\" }}""#).unwrap();
        let Tok::Interp(parts) = &tokens[0].tok else {
            panic!("{:?}", tokens[0].tok)
        };
        assert_eq!(parts.len(), 5);
        assert_eq!(parts[0], InterpPart::Text("a{ ".into()));
        let InterpPart::Hole {
            tokens: hole,
            width,
            format,
            pos,
        } = &parts[1]
        else {
            panic!()
        };
        assert_eq!(hole[0].tok, Tok::Ident("x".into()));
        assert_eq!(hole[1].tok, Tok::Eof);
        assert_eq!((*width, format.as_deref()), (Some(-4), Some("F2")));
        assert_eq!(*pos, Pos { line: 1, col: 7 });
        // Commas inside parentheses belong to the expression.
        let InterpPart::Hole {
            tokens: hole,
            width: None,
            ..
        } = &parts[3]
        else {
            panic!()
        };
        assert_eq!(hole.len(), 7);
        assert_eq!(parts[4], InterpPart::Text(" \"q\" }".into()));
        let err = lex(r#"$"a } b""#).unwrap_err();
        assert!(err.msg.contains("lone `}`"));
        assert!(lex(r#"$"{}""#).unwrap_err().msg.contains("empty"));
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

    #[test]
    fn floats_hex_and_chars() {
        assert_eq!(
            toks("3.25 1e3 2.5E-2 0x1F 7 'a' '\\n' '\\''"),
            [
                Tok::Float(3.25),
                Tok::Float(1000.0),
                Tok::Float(0.025),
                Tok::Int(31),
                Tok::Int(7),
                Tok::Char('a'),
                Tok::Char('\n'),
                Tok::Char('\''),
                Tok::Eof
            ]
        );
        // `1.x` is a number, then a field access; `2e` is a number, then a name.
        assert!(lex("1.x").is_ok());
        assert_eq!(lex("''").unwrap_err().msg, "empty character literal");
        assert_eq!(lex("0x").unwrap_err().msg, "`0x` needs hexadecimal digits");
    }

    #[test]
    fn bitwise_operators() {
        assert_eq!(
            toks("a & b | c ^ ~d << 2 >> 1 && e || f <- g"),
            [
                Tok::Ident("a".into()),
                Tok::Amp,
                Tok::Ident("b".into()),
                Tok::Pipe,
                Tok::Ident("c".into()),
                Tok::Caret,
                Tok::Tilde,
                Tok::Ident("d".into()),
                Tok::Shl,
                Tok::Int(2),
                Tok::Shr,
                Tok::Int(1),
                Tok::AndAnd,
                Tok::Ident("e".into()),
                Tok::OrOr,
                Tok::Ident("f".into()),
                Tok::Arrow,
                Tok::Ident("g".into()),
                Tok::Eof
            ]
        );
    }
}
