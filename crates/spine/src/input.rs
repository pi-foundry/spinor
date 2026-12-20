//! Where `scanf`, `getchar` and the other readers get their characters:
//! standard input, or any reader a host gives (tests use a string). One
//! [`Input`] is shared by every spin of a run, so a character pushed back
//! by one read is seen by the next, as with C's `ungetc`.

use std::io::{BufRead, BufReader, Read};
use std::sync::{Mutex, MutexGuard};

/// A source of characters, read one at a time with one character of
/// look-ahead.
pub trait CharSource {
    /// The next character, without taking it; `None` at the end.
    fn peek(&mut self) -> Option<char>;
    /// Take the next character; `None` at the end.
    fn next_char(&mut self) -> Option<char>;
}

/// Standard input, or another reader, shared by all spins.
pub struct Input {
    inner: Mutex<Reader>,
}

impl Input {
    /// The process's standard input.
    pub fn stdin() -> Input {
        Input::from_reader(Box::new(BufReader::new(std::io::stdin())))
    }

    /// A fixed text, as if typed on standard input.
    pub fn from_text(text: impl Into<String>) -> Input {
        Input::from_reader(Box::new(std::io::Cursor::new(text.into().into_bytes())))
    }

    pub fn from_reader(reader: Box<dyn BufRead + Send>) -> Input {
        Input {
            inner: Mutex::new(Reader {
                reader,
                peeked: None,
            }),
        }
    }

    /// Exclusive access for one whole read (a `scanf` call reads all its
    /// values without another spin taking characters in between). Do not
    /// hold it across a call that can switch spins.
    pub fn lock(&self) -> MutexGuard<'_, Reader> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// The reader inside an [`Input`]; use it through [`CharSource`].
pub struct Reader {
    reader: Box<dyn BufRead + Send>,
    peeked: Option<Option<char>>,
}

impl Reader {
    /// One UTF-8 character from the reader; invalid bytes read as U+FFFD.
    fn read_char(&mut self) -> Option<char> {
        let mut first = [0u8; 1];
        if self.reader.read(&mut first).ok()? == 0 {
            return None;
        }
        let len = match first[0] {
            0x00..=0x7f => return Some(first[0] as char),
            0xc0..=0xdf => 2,
            0xe0..=0xef => 3,
            0xf0..=0xf7 => 4,
            _ => return Some(char::REPLACEMENT_CHARACTER),
        };
        let mut bytes = vec![first[0]];
        for _ in 1..len {
            let next = self.reader.fill_buf().ok()?.first().copied();
            match next {
                Some(b) if b & 0xc0 == 0x80 => {
                    bytes.push(b);
                    self.reader.consume(1);
                }
                _ => return Some(char::REPLACEMENT_CHARACTER),
            }
        }
        Some(
            std::str::from_utf8(&bytes)
                .ok()
                .and_then(|s| s.chars().next())
                .unwrap_or(char::REPLACEMENT_CHARACTER),
        )
    }
}

impl CharSource for Reader {
    fn peek(&mut self) -> Option<char> {
        if self.peeked.is_none() {
            self.peeked = Some(self.read_char());
        }
        self.peeked.flatten()
    }

    fn next_char(&mut self) -> Option<char> {
        match self.peeked.take() {
            Some(c) => c,
            None => self.read_char(),
        }
    }
}

/// The characters of a string, for `sscanf`.
pub struct StrSource<'a> {
    chars: std::iter::Peekable<std::str::Chars<'a>>,
}

impl<'a> StrSource<'a> {
    pub fn new(text: &'a str) -> StrSource<'a> {
        StrSource {
            chars: text.chars().peekable(),
        }
    }
}

impl CharSource for StrSource<'_> {
    fn peek(&mut self) -> Option<char> {
        self.chars.peek().copied()
    }

    fn next_char(&mut self) -> Option<char> {
        self.chars.next()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_utf8_with_look_ahead() {
        let input = Input::from_text("añ€😀");
        let mut r = input.lock();
        assert_eq!(r.peek(), Some('a'));
        assert_eq!(r.next_char(), Some('a'));
        assert_eq!(r.next_char(), Some('ñ'));
        assert_eq!(r.peek(), Some('€'));
        assert_eq!(r.next_char(), Some('€'));
        assert_eq!(r.next_char(), Some('😀'));
        assert_eq!(r.peek(), None);
        assert_eq!(r.next_char(), None);
    }
}
