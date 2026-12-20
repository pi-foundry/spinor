//! C's `scanf` reading: `%d %i %u %o %x %f %e %g %a %c %s %[...] %n %%`,
//! widths, `*` to skip a value, and C's whitespace rules. It returns the
//! number of values stored, or -1 (EOF) when the input ends before the
//! first conversion.

use spine::ast::Type;
use spine::input::CharSource;
use spine::value::Value;

/// What a conversion stores.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Int,
    Float,
    /// `%c`: one char (or a string, with a width above 1).
    Chars,
    Str,
    /// `%n`: the count of characters read so far.
    Count,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spec {
    pub skip: bool,
    pub width: Option<usize>,
    pub conv: char,
    /// For `%[...]`: the set, and whether it is negated (`%[^...]`).
    pub set: Vec<(char, char)>,
    pub negated: bool,
}

impl Spec {
    pub fn kind(&self) -> Kind {
        match self.conv {
            'd' | 'i' | 'u' | 'o' | 'x' | 'X' => Kind::Int,
            'c' => Kind::Chars,
            's' | '[' => Kind::Str,
            'n' => Kind::Count,
            _ => Kind::Float,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece {
    /// Whitespace in the format: skips any whitespace in the input.
    Space,
    /// A character that must come next (`%%` is a `%` here).
    Literal(char),
    Spec(Spec),
}

pub fn parse(format: &str) -> Result<Vec<Piece>, String> {
    let mut pieces = Vec::new();
    let mut chars = format.chars().peekable();
    while let Some(c) = chars.next() {
        if c.is_whitespace() {
            while chars.peek().is_some_and(|c| c.is_whitespace()) {
                chars.next();
            }
            pieces.push(Piece::Space);
            continue;
        }
        if c != '%' {
            pieces.push(Piece::Literal(c));
            continue;
        }
        if chars.peek() == Some(&'%') {
            chars.next();
            pieces.push(Piece::Literal('%'));
            continue;
        }
        let skip = chars.peek() == Some(&'*');
        if skip {
            chars.next();
        }
        let mut width: Option<usize> = None;
        while let Some(d) = chars.peek().and_then(|c| c.to_digit(10)) {
            width = Some(width.unwrap_or(0) * 10 + d as usize);
            chars.next();
        }
        if width == Some(0) {
            return Err("a width of 0 is not allowed in a scanf format".into());
        }
        while matches!(chars.peek(), Some('h' | 'l' | 'L' | 'j' | 'z' | 't')) {
            chars.next();
        }
        let conv = chars
            .next()
            .ok_or("the format ends with a lone `%` (write `%%` for a percent sign)")?;
        let mut spec = Spec {
            skip,
            width,
            conv,
            set: Vec::new(),
            negated: false,
        };
        match conv {
            'd' | 'i' | 'u' | 'o' | 'x' | 'X' | 'f' | 'F' | 'e' | 'E' | 'g' | 'G' | 'a' | 'A'
            | 'c' | 's' | 'n' => {}
            '[' => {
                if chars.peek() == Some(&'^') {
                    chars.next();
                    spec.negated = true;
                }
                let mut members: Vec<char> = Vec::new();
                // A `]` right after `[` or `[^` is part of the set.
                if chars.peek() == Some(&']') {
                    chars.next();
                    members.push(']');
                }
                loop {
                    match chars.next() {
                        None => return Err("`%[` has no closing `]`".into()),
                        Some(']') => break,
                        Some(c) => members.push(c),
                    }
                }
                let mut i = 0;
                while i < members.len() {
                    if i + 2 < members.len() && members[i + 1] == '-' {
                        spec.set.push((members[i], members[i + 2]));
                        i += 3;
                    } else {
                        spec.set.push((members[i], members[i]));
                        i += 1;
                    }
                }
            }
            'p' => return Err("`%p` needs pointers, which Spine does not have".into()),
            c => return Err(format!("unknown conversion `%{c}`")),
        }
        pieces.push(Piece::Spec(spec));
    }
    Ok(pieces)
}

/// The stored conversions of a format, in order.
pub fn stored(pieces: &[Piece]) -> Vec<&Spec> {
    pieces
        .iter()
        .filter_map(|p| match p {
            Piece::Spec(spec) if !spec.skip => Some(spec),
            _ => None,
        })
        .collect()
}

/// Whether a variable of type `ty` can take this conversion's value.
pub fn suits(spec: &Spec, ty: &Type) -> Result<(), String> {
    let ok = match spec.kind() {
        Kind::Int | Kind::Count => *ty == Type::Int,
        Kind::Float => *ty == Type::Float,
        Kind::Chars => *ty == Type::Char || *ty == Type::Str,
        Kind::Str => *ty == Type::Str,
    };
    if ok {
        return Ok(());
    }
    let need = match spec.kind() {
        Kind::Int | Kind::Count => "an int variable",
        Kind::Float => "a float variable",
        Kind::Chars => "a char or string variable",
        Kind::Str => "a string variable",
    };
    let name = ty.to_string();
    let a = if name.starts_with(['a', 'e', 'i', 'o', 'u']) {
        "an"
    } else {
        "a"
    };
    Err(format!("needs {need}, found {a} {name}"))
}

/// Counts what was read, for `%n`.
struct Counted<'a> {
    src: &'a mut dyn CharSource,
    read: i64,
}

impl Counted<'_> {
    fn peek(&mut self) -> Option<char> {
        self.src.peek()
    }

    fn next(&mut self) -> Option<char> {
        let c = self.src.next_char();
        if c.is_some() {
            self.read += 1;
        }
        c
    }

    fn skip_space(&mut self) {
        while self.peek().is_some_and(char::is_whitespace) {
            self.next();
        }
    }

    /// Take the next character if it passes `ok` and the width allows.
    fn take_if(&mut self, left: &mut usize, ok: impl Fn(char) -> bool) -> Option<char> {
        if *left == 0 {
            return None;
        }
        let c = self.peek().filter(|c| ok(*c))?;
        *left -= 1;
        self.next();
        Some(c)
    }
}

/// How one conversion went.
enum Outcome {
    Stored(Value),
    /// The input ended before anything was read.
    Eof,
    /// The input did not fit the conversion.
    NoMatch,
}

/// Read `format` from `src`. `targets` holds the current values of the
/// variables, which tell each conversion what type to store. Returns the
/// count (or -1) and the values to store, by target position.
pub fn scan(
    src: &mut dyn CharSource,
    format: &str,
    targets: &[Value],
) -> Result<(i64, Vec<Option<Value>>), String> {
    let pieces = parse(format)?;
    let mut input = Counted { src, read: 0 };
    let mut stores = vec![None; targets.len()];
    let mut count = 0i64;
    let mut converted_any = false;
    let mut target = 0usize;
    let eof = |converted_any: bool, count: i64| if converted_any { count } else { -1 };
    for piece in &pieces {
        match piece {
            Piece::Space => input.skip_space(),
            Piece::Literal(c) => {
                if *c == '%' {
                    input.skip_space();
                }
                match input.peek() {
                    None => return Ok((eof(converted_any, count), stores)),
                    Some(got) if got == *c => {
                        input.next();
                    }
                    Some(_) => return Ok((count, stores)),
                }
            }
            Piece::Spec(spec) => {
                let current = if spec.skip {
                    None
                } else {
                    let value = targets
                        .get(target)
                        .ok_or("the format has more conversions than variables")?;
                    target += 1;
                    Some((target - 1, value))
                };
                let outcome = convert(&mut input, spec, current.map(|(_, v)| v))?;
                match outcome {
                    Outcome::Eof => return Ok((eof(converted_any, count), stores)),
                    Outcome::NoMatch => return Ok((count, stores)),
                    Outcome::Stored(value) => {
                        if spec.conv != 'n' {
                            converted_any = true;
                        }
                        if let Some((i, _)) = current {
                            stores[i] = Some(value);
                            if spec.conv != 'n' {
                                count += 1;
                            }
                        }
                    }
                }
            }
        }
    }
    Ok((count, stores))
}

fn convert(input: &mut Counted, spec: &Spec, current: Option<&Value>) -> Result<Outcome, String> {
    let kind = spec.kind();
    if kind == Kind::Count {
        return Ok(Outcome::Stored(Value::Int(input.read)));
    }
    if !matches!(kind, Kind::Chars) && spec.conv != '[' {
        input.skip_space();
    }
    if input.peek().is_none() {
        return Ok(Outcome::Eof);
    }
    let mut left = spec.width.unwrap_or(usize::MAX);
    match kind {
        Kind::Int => {
            let mut text = String::new();
            if let Some(c) = input.take_if(&mut left, |c| c == '+' || c == '-') {
                text.push(c);
            }
            let mut radix = match spec.conv {
                'o' => 8,
                'x' | 'X' => 16,
                'i' => 0,
                _ => 10,
            };
            let mut digits = String::new();
            if radix == 0 || radix == 16 {
                if let Some(zero) = input.take_if(&mut left, |c| c == '0') {
                    if input.take_if(&mut left, |c| c == 'x' || c == 'X').is_some() {
                        radix = 16;
                    } else {
                        digits.push(zero);
                        if radix == 0 {
                            radix = 8;
                        }
                    }
                } else if radix == 0 {
                    radix = 10;
                }
            }
            while let Some(c) = input.take_if(&mut left, |c| c.is_digit(radix)) {
                digits.push(c);
            }
            if digits.is_empty() {
                return Ok(Outcome::NoMatch);
            }
            // Out of range: the nearest end, as C's strtol gives.
            let negative = text == "-";
            let magnitude = u64::from_str_radix(&digits, radix).unwrap_or(u64::MAX);
            let n = if matches!(spec.conv, 'u' | 'o' | 'x' | 'X') {
                let n = magnitude as i64;
                if negative { n.wrapping_neg() } else { n }
            } else if negative {
                if magnitude > i64::MAX as u64 {
                    i64::MIN
                } else {
                    -(magnitude as i64)
                }
            } else {
                i64::try_from(magnitude).unwrap_or(i64::MAX)
            };
            Ok(Outcome::Stored(Value::Int(n)))
        }
        Kind::Float => {
            let mut text = String::new();
            if let Some(c) = input.take_if(&mut left, |c| c == '+' || c == '-') {
                text.push(c);
            }
            // inf, infinity, nan
            if input.peek().is_some_and(|c| "iInN".contains(c)) {
                let mut word = String::new();
                while let Some(c) = input.take_if(&mut left, |c| c.is_ascii_alphabetic()) {
                    word.push(c);
                }
                let lower = word.to_ascii_lowercase();
                return Ok(match lower.as_str() {
                    "inf" | "infinity" => Outcome::Stored(Value::Float(if text == "-" {
                        f64::NEG_INFINITY
                    } else {
                        f64::INFINITY
                    })),
                    "nan" => Outcome::Stored(Value::Float(f64::NAN)),
                    _ => Outcome::NoMatch,
                });
            }
            let mut digits = 0;
            while let Some(c) = input.take_if(&mut left, |c| c.is_ascii_digit()) {
                text.push(c);
                digits += 1;
            }
            if let Some(dot) = input.take_if(&mut left, |c| c == '.') {
                text.push(dot);
                while let Some(c) = input.take_if(&mut left, |c| c.is_ascii_digit()) {
                    text.push(c);
                    digits += 1;
                }
            }
            if digits == 0 {
                return Ok(Outcome::NoMatch);
            }
            if let Some(e) = input.take_if(&mut left, |c| c == 'e' || c == 'E') {
                text.push(e);
                if let Some(s) = input.take_if(&mut left, |c| c == '+' || c == '-') {
                    text.push(s);
                }
                let mut exp_digits = 0;
                while let Some(c) = input.take_if(&mut left, |c| c.is_ascii_digit()) {
                    text.push(c);
                    exp_digits += 1;
                }
                if exp_digits == 0 {
                    return Ok(Outcome::NoMatch);
                }
            }
            match text.parse::<f64>() {
                Ok(x) => Ok(Outcome::Stored(Value::Float(x))),
                Err(_) => Ok(Outcome::NoMatch),
            }
        }
        Kind::Chars => {
            let want = spec.width.unwrap_or(1);
            let mut text = String::new();
            for _ in 0..want {
                match input.next() {
                    Some(c) => text.push(c),
                    None => break,
                }
            }
            if text.is_empty() {
                return Ok(Outcome::Eof);
            }
            Ok(Outcome::Stored(match current {
                Some(Value::Char(_)) => Value::Char(text.chars().next().unwrap_or('\0')),
                _ => Value::Str(text.into()),
            }))
        }
        Kind::Str => {
            let mut text = String::new();
            let in_set = |c: char| {
                let hit = spec.set.iter().any(|(lo, hi)| *lo <= c && c <= *hi);
                hit != spec.negated
            };
            loop {
                let next = if spec.conv == '[' {
                    input.take_if(&mut left, in_set)
                } else {
                    input.take_if(&mut left, |c| !c.is_whitespace())
                };
                match next {
                    Some(c) => text.push(c),
                    None => break,
                }
            }
            if text.is_empty() {
                return Ok(Outcome::NoMatch);
            }
            Ok(Outcome::Stored(Value::Str(text.into())))
        }
        Kind::Count => unreachable!("handled above"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use spine::input::StrSource;

    fn run(input: &str, format: &str, targets: &[Value]) -> (i64, Vec<String>) {
        let mut src = StrSource::new(input);
        let (n, stores) = scan(&mut src, format, targets).unwrap();
        (
            n,
            stores
                .into_iter()
                .map(|v| v.map_or("-".into(), |v| format!("{v:?}")))
                .collect(),
        )
    }

    #[test]
    fn numbers_words_and_counts() {
        let (i, f, s, c) = (
            Value::Int(0),
            Value::Float(0.0),
            Value::Str("".into()),
            Value::Char(' '),
        );
        assert_eq!(
            run("  42 -7", "%d%d", &[i.clone(), i.clone()]),
            (2, vec!["42".into(), "-7".into()])
        );
        assert_eq!(
            run("3.5e2 ana", "%f %s", &[f.clone(), s.clone()]),
            (2, vec!["350.0".into(), "\"ana\"".into()])
        );
        assert_eq!(
            run("0x1f 017 9", "%i %i %i", &[i.clone(), i.clone(), i.clone()]),
            (3, vec!["31".into(), "15".into(), "9".into()])
        );
        assert_eq!(
            run("ff 777", "%x %o", &[i.clone(), i.clone()]),
            (2, vec!["255".into(), "511".into()])
        );
        assert_eq!(
            run("12345", "%2d%3d", &[i.clone(), i.clone()]),
            (2, vec!["12".into(), "345".into()])
        );
        assert_eq!(
            run("a b", "%c%c%c", &[c.clone(), c.clone(), c.clone()]),
            (3, vec!["'a'".into(), "' '".into(), "'b'".into()])
        );
        assert_eq!(
            run("key=value;", "%[^=]=%[a-z]", &[s.clone(), s.clone()]),
            (2, vec!["\"key\"".into(), "\"value\"".into()])
        );
        assert_eq!(
            run("10 20", "%*d %d%n", &[i.clone(), i.clone()]),
            (1, vec!["20".into(), "5".into()])
        );
        assert_eq!(
            run("50%", "%d%%", std::slice::from_ref(&i)),
            (1, vec!["50".into()])
        );
    }

    #[test]
    fn failures_and_end_of_input() {
        let i = Value::Int(0);
        assert_eq!(run("", "%d", std::slice::from_ref(&i)).0, -1);
        assert_eq!(run("   ", "%d", std::slice::from_ref(&i)).0, -1);
        assert_eq!(
            run("abc", "%d", std::slice::from_ref(&i)),
            (0, vec!["-".into()])
        );
        assert_eq!(
            run("1 x", "%d %d", &[i.clone(), i.clone()]),
            (1, vec!["1".into(), "-".into()])
        );
        assert_eq!(run("1", "%d %d", &[i.clone(), i.clone()]).0, 1);
        assert_eq!(run("x=1", "y=%d", std::slice::from_ref(&i)).0, 0);
    }

    /// C's own `sscanf` with two int, two double or two string targets.
    fn c_scan(input: &str, format: &str, kind: &str) -> (i64, Vec<String>) {
        let input_c = std::ffi::CString::new(input).unwrap();
        let fmt_c = std::ffi::CString::new(format).unwrap();
        unsafe {
            match kind {
                "int" => {
                    let (mut a, mut b): (libc::c_longlong, libc::c_longlong) = (0, 0);
                    let cfmt = std::ffi::CString::new(
                        format
                            .replace("%d", "%lld")
                            .replace("%i", "%lli")
                            .replace("%x", "%llx"),
                    )
                    .unwrap();
                    let n = libc::sscanf(input_c.as_ptr(), cfmt.as_ptr(), &mut a, &mut b);
                    (n as i64, vec![a.to_string(), b.to_string()])
                }
                "float" => {
                    let (mut a, mut b) = (0f64, 0f64);
                    let cfmt = std::ffi::CString::new(
                        format
                            .replace("%f", "%lf")
                            .replace("%g", "%lg")
                            .replace("%e", "%le"),
                    )
                    .unwrap();
                    let n = libc::sscanf(input_c.as_ptr(), cfmt.as_ptr(), &mut a, &mut b);
                    (n as i64, vec![format!("{a:?}"), format!("{b:?}")])
                }
                _ => {
                    let mut a = [0u8; 64];
                    let mut b = [0u8; 64];
                    let n = libc::sscanf(
                        input_c.as_ptr(),
                        fmt_c.as_ptr(),
                        a.as_mut_ptr(),
                        b.as_mut_ptr(),
                    );
                    let s = |buf: &[u8]| {
                        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
                        format!("{:?}", String::from_utf8_lossy(&buf[..end]))
                    };
                    (n as i64, vec![s(&a), s(&b)])
                }
            }
        }
    }

    #[test]
    fn matches_the_c_library() {
        let cases: &[(&str, &str, &str)] = &[
            ("int", "%d %d", "12 34"),
            ("int", "%d %d", "  -5\n\t+6"),
            ("int", "%d%d", "7"),
            ("int", "%d %d", ""),
            ("int", "%d %d", "x"),
            ("int", "%3d%d", "123456"),
            ("int", "%i %i", "0x1A 010"),
            ("int", "%x %x", "ff 0x10"),
            ("int", "%d,%d", "3,4"),
            ("int", "%d,%d", "3;4"),
            ("int", "a%db%d", "a1b2"),
            ("float", "%f %f", "1.5 -2e3"),
            ("float", "%g %e", ".5 7"),
            ("float", "%f %f", "inf nan"),
            ("float", "%f%f", "1.25abc"),
            ("str", "%s %s", "hello  world"),
            ("str", "%3s%s", "abcdef"),
            ("str", "%[a-z]%s", "abc123"),
            ("str", "%[^,],%s", "x y,z"),
            ("str", "%s %s", "one"),
        ];
        for (kind, format, input) in cases {
            let input = input.replace("\\n", "\n").replace("\\t", "\t");
            let target = match *kind {
                "int" => Value::Int(0),
                "float" => Value::Float(0.0),
                _ => Value::Str("".into()),
            };
            let mut src = StrSource::new(&input);
            let (n, stores) = scan(&mut src, format, &[target.clone(), target.clone()]).unwrap();
            let (c_n, c_values) = c_scan(&input, format, kind);
            assert_eq!(n, c_n, "count for {format:?} on {input:?}");
            for (i, store) in stores.iter().enumerate().take(n.max(0) as usize) {
                let ours = match store {
                    Some(Value::Str(s)) => format!("{s:?}"),
                    Some(Value::Float(x)) => format!("{x:?}"),
                    Some(v) => v.to_string(),
                    None => "-".into(),
                };
                assert_eq!(ours, c_values[i], "value {i} for {format:?} on {input:?}");
            }
        }
    }
}
