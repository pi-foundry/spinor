//! C's `printf` formatting, without pointers: `%d %i %u %o %x %X %f %F %e
//! %E %g %G %a %A %c %s %%`, the flags `- + space # 0`, width and
//! precision (also `*`). Length modifiers (`l`, `ll`, `h`, `z`, ...) are
//! read and ignored, since a Spine int is always 64 bits. Output matches
//! the C library's; the tests compare with the system's `snprintf`.

use crate::ast::Type;
use crate::value::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Flags {
    pub minus: bool,
    pub plus: bool,
    pub space: bool,
    pub hash: bool,
    pub zero: bool,
    /// `'`: thousands separators, written as commas (glibc writes them
    /// only in a locale that has them; Spine always does).
    pub group: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Count {
    Fixed(usize),
    /// `*`: taken from the next argument.
    Star,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spec {
    pub flags: Flags,
    pub width: Option<Count>,
    pub precision: Option<Count>,
    pub conv: char,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece {
    Text(String),
    Spec(Spec),
}

/// What kind of value a conversion takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Int,
    Float,
    Char,
    Str,
}

impl Spec {
    pub fn kind(&self) -> Kind {
        match self.conv {
            'd' | 'i' | 'u' | 'o' | 'x' | 'X' => Kind::Int,
            'c' => Kind::Char,
            's' => Kind::Str,
            _ => Kind::Float,
        }
    }
}

/// Split a format into text and conversions.
pub fn parse(format: &str) -> Result<Vec<Piece>, String> {
    let mut pieces = Vec::new();
    let mut text = String::new();
    let mut chars = format.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '%' {
            text.push(c);
            continue;
        }
        if chars.peek() == Some(&'%') {
            chars.next();
            text.push('%');
            continue;
        }
        let mut flags = Flags::default();
        while let Some(&f) = chars.peek() {
            match f {
                '-' => flags.minus = true,
                '+' => flags.plus = true,
                ' ' => flags.space = true,
                '#' => flags.hash = true,
                '0' => flags.zero = true,
                '\'' => flags.group = true,
                _ => break,
            }
            chars.next();
        }
        let count = |chars: &mut std::iter::Peekable<std::str::Chars>| -> Option<Count> {
            if chars.peek() == Some(&'*') {
                chars.next();
                return Some(Count::Star);
            }
            let mut n: Option<usize> = None;
            while let Some(d) = chars.peek().and_then(|c| c.to_digit(10)) {
                n = Some(n.unwrap_or(0).saturating_mul(10).saturating_add(d as usize));
                chars.next();
            }
            n.map(Count::Fixed)
        };
        let width = count(&mut chars);
        let precision = if chars.peek() == Some(&'.') {
            chars.next();
            Some(count(&mut chars).unwrap_or(Count::Fixed(0)))
        } else {
            None
        };
        while matches!(chars.peek(), Some('h' | 'l' | 'L' | 'j' | 'z' | 't')) {
            chars.next();
        }
        let conv = match chars.next() {
            Some(
                c @ ('d' | 'i' | 'u' | 'o' | 'x' | 'X' | 'f' | 'F' | 'e' | 'E' | 'g' | 'G' | 'a'
                | 'A' | 'c' | 's'),
            ) => c,
            Some('p') => return Err("`%p` needs pointers, which Spine does not have".into()),
            Some('n') => return Err("`%n` is not supported by printf in Spine".into()),
            Some(c) => return Err(format!("unknown conversion `%{c}`")),
            None => {
                return Err(
                    "the format ends with a lone `%` (write `%%` for a percent sign)".into(),
                );
            }
        };
        if !text.is_empty() {
            pieces.push(Piece::Text(std::mem::take(&mut text)));
        }
        pieces.push(Piece::Spec(Spec {
            flags,
            width,
            precision,
            conv,
        }));
    }
    if !text.is_empty() {
        pieces.push(Piece::Text(text));
    }
    Ok(pieces)
}

/// The argument kinds a format takes, in order (`*` takes an int).
pub fn wanted(pieces: &[Piece]) -> Vec<(String, Kind)> {
    let mut out = Vec::new();
    for piece in pieces {
        if let Piece::Spec(spec) = piece {
            if spec.width == Some(Count::Star) {
                out.push(("*".to_string(), Kind::Int));
            }
            if spec.precision == Some(Count::Star) {
                out.push((".*".to_string(), Kind::Int));
            }
            out.push((format!("%{}", spec.conv), spec.kind()));
        }
    }
    out
}

/// Whether a value of type `ty` suits `kind`, and if not, the message.
pub fn suits(kind: Kind, ty: &Type) -> Result<(), String> {
    let ok = match kind {
        Kind::Int => matches!(ty, Type::Int | Type::Char),
        Kind::Float => matches!(ty, Type::Float),
        Kind::Char => matches!(ty, Type::Char | Type::Int),
        Kind::Str => matches!(ty, Type::Str),
    };
    if ok {
        return Ok(());
    }
    let need = match kind {
        Kind::Int => "an int",
        Kind::Float => "a float",
        Kind::Char => "a char",
        Kind::Str => "a string",
    };
    let hint = match (kind, ty) {
        (Kind::Float, Type::Int | Type::Char) => " (convert it with `(float) ...`)",
        (Kind::Int, Type::Float) => " (convert it with `(int) ...`)",
        (Kind::Str, Type::Int | Type::Float | Type::Char | Type::Bool) => {
            " (use the matching conversion, such as `%d`, or `(string) ...`)"
        }
        (_, Type::Optional(_)) => " (check it with `!= nil` first)",
        _ => "",
    };
    Err(format!("needs {need}, found {}{hint}", article(ty)))
}

/// The C format for a `$"..."` hole: its C# format (`F2`, `E3`, `G`, `D5`,
/// `X`, `x`, `N2`) and width (negative: left-aligned) as a printf format
/// with one conversion, and the kind of value it takes. `{x,8:F2}` gives
/// `%8.2f`, `{n,-5:D3}` gives `%-5.3d`, and `N2` gives `%'.2f`.
pub fn hole_format(format: &str, width: Option<i64>) -> Result<(String, Kind), String> {
    let mut chars = format.chars();
    let letter = chars.next().ok_or("an empty format after `:`")?;
    let digits: String = chars.collect();
    let precision: Option<usize> = if digits.is_empty() {
        None
    } else {
        match digits.parse() {
            Ok(n) if n <= 99 => Some(n),
            _ => {
                return Err(format!(
                    "`{format}`: after the letter comes a precision from 0 to 99"
                ));
            }
        }
    };
    let (conv, default, kind, group) = match letter {
        'F' | 'f' => ('f', Some(2), Kind::Float, false),
        'E' => ('E', Some(6), Kind::Float, false),
        'e' => ('e', Some(6), Kind::Float, false),
        'G' => ('G', None, Kind::Float, false),
        'g' => ('g', None, Kind::Float, false),
        'N' | 'n' => ('f', Some(2), Kind::Float, true),
        'D' | 'd' => ('d', None, Kind::Int, false),
        'X' => ('X', None, Kind::Int, false),
        'x' => ('x', None, Kind::Int, false),
        other => {
            return Err(format!(
                "unknown format `{other}` (use F, E, G, N, D, X or x, as in C#)"
            ));
        }
    };
    let mut out = String::from("%");
    if group {
        out.push('\'');
    }
    if let Some(w) = width {
        if w < 0 {
            out.push('-');
        }
        out.push_str(&w.unsigned_abs().to_string());
    }
    if let Some(p) = precision.or(default) {
        out.push_str(&format!(".{p}"));
    }
    out.push(conv);
    Ok((out, kind))
}

/// "a string", "an int": a type with its article, for messages.
pub fn article(ty: &Type) -> String {
    let name = ty.to_string();
    let vowel = name.starts_with(['a', 'e', 'i', 'o', 'u']);
    format!("{} {name}", if vowel { "an" } else { "a" })
}

/// Format `args` by `format`, as C's `sprintf` would.
pub fn sprintf(format: &str, args: &[Value]) -> Result<String, String> {
    let pieces = parse(format)?;
    let mut args = args.iter();
    let mut out = String::new();
    let mut next = |what: &str| {
        args.next()
            .ok_or_else(|| format!("the format needs more values ({what} has none)"))
    };
    for piece in &pieces {
        let spec = match piece {
            Piece::Text(text) => {
                out.push_str(text);
                continue;
            }
            Piece::Spec(spec) => *spec,
        };
        let mut flags = spec.flags;
        let width = match spec.width {
            None => 0,
            Some(Count::Fixed(n)) => n,
            Some(Count::Star) => {
                let n = int_of(next("`*`")?, "*")?;
                if n < 0 {
                    flags.minus = true;
                }
                n.unsigned_abs() as usize
            }
        };
        let precision = match spec.precision {
            None => None,
            Some(Count::Fixed(n)) => Some(n),
            // A negative `*` precision counts as none, as in C.
            Some(Count::Star) => usize::try_from(int_of(next("`.*`")?, ".*")?).ok(),
        };
        let value = next(&format!("`%{}`", spec.conv))?;
        // A precision on an integer turns off zero padding, as in C.
        if spec.kind() == Kind::Int && precision.is_some() {
            flags.zero = false;
        }
        let body = match spec.conv {
            'd' | 'i' => int_signed(int_of(value, "%d")?, flags, precision),
            'u' | 'o' | 'x' | 'X' => {
                int_unsigned(int_of(value, "%u")? as u64, spec.conv, flags, precision)
            }
            'c' => {
                flags.zero = false;
                char_of(value)?.to_string()
            }
            's' => {
                flags.zero = false;
                let Value::Str(s) = value else {
                    return Err(format!("`%s` needs a string, got a {}", value.type_name()));
                };
                match precision {
                    Some(p) => s.chars().take(p).collect(),
                    None => s.to_string(),
                }
            }
            conv => {
                let x = float_of(value)?;
                if !x.is_finite() {
                    flags.zero = false;
                }
                float(x, conv, flags, precision)
            }
        };
        pad(&mut out, &body, width, flags);
    }
    Ok(out)
}

fn int_of(value: &Value, conv: &str) -> Result<i64, String> {
    match value {
        Value::Int(n) => Ok(*n),
        Value::Char(c) => Ok(i64::from(u32::from(*c))),
        Value::Bool(b) => Ok(i64::from(*b)),
        other => Err(format!(
            "`{conv}` needs an int, got a {}",
            other.type_name()
        )),
    }
}

fn float_of(value: &Value) -> Result<f64, String> {
    match value {
        Value::Float(x) => Ok(*x),
        Value::Int(n) => Ok(*n as f64),
        Value::Char(c) => Ok(f64::from(u32::from(*c))),
        other => Err(format!("`%f` needs a float, got a {}", other.type_name())),
    }
}

fn char_of(value: &Value) -> Result<char, String> {
    match value {
        Value::Char(c) => Ok(*c),
        Value::Int(n) => u32::try_from(*n)
            .ok()
            .and_then(char::from_u32)
            .ok_or_else(|| format!("{n} is not a character")),
        other => Err(format!("`%c` needs a char, got a {}", other.type_name())),
    }
}

/// Pad `body` to `width`: spaces on the left (or right with `-`), or zeros
/// after the sign and any `0x` with `0`.
fn pad(out: &mut String, body: &str, width: usize, flags: Flags) {
    let len = body.chars().count();
    if len >= width {
        out.push_str(body);
        return;
    }
    let fill = width - len;
    if flags.minus {
        out.push_str(body);
        out.extend(std::iter::repeat_n(' ', fill));
    } else if flags.zero {
        let prefix_len = prefix_len(body);
        out.push_str(&body[..prefix_len]);
        out.extend(std::iter::repeat_n('0', fill));
        out.push_str(&body[prefix_len..]);
    } else {
        out.extend(std::iter::repeat_n(' ', fill));
        out.push_str(body);
    }
}

/// The sign and `0x` at the start of a number, where zero padding goes after.
fn prefix_len(body: &str) -> usize {
    let mut n = 0;
    if body.starts_with(['-', '+', ' ']) {
        n = 1;
    }
    if body[n..].starts_with("0x") || body[n..].starts_with("0X") {
        n += 2;
    }
    n
}

fn sign(negative: bool, flags: Flags) -> &'static str {
    if negative {
        "-"
    } else if flags.plus {
        "+"
    } else if flags.space {
        " "
    } else {
        ""
    }
}

fn int_signed(n: i64, flags: Flags, precision: Option<usize>) -> String {
    let mut digits = min_digits(n.unsigned_abs().to_string(), n == 0, precision);
    if flags.group {
        digits = group(&digits);
    }
    format!("{}{digits}", sign(n < 0, flags))
}

fn min_digits(digits: String, zero: bool, precision: Option<usize>) -> String {
    match precision {
        Some(0) if zero => String::new(),
        Some(p) if digits.len() < p => format!("{}{digits}", "0".repeat(p - digits.len())),
        _ => digits,
    }
}

fn int_unsigned(n: u64, conv: char, flags: Flags, precision: Option<usize>) -> String {
    let digits = match conv {
        'o' => format!("{n:o}"),
        'x' => format!("{n:x}"),
        'X' => format!("{n:X}"),
        _ => n.to_string(),
    };
    let mut digits = min_digits(digits, n == 0, precision);
    if flags.group && conv == 'u' {
        digits = group(&digits);
    }
    let mut prefix = "";
    if flags.hash {
        match conv {
            'o' if !digits.starts_with('0') => digits.insert(0, '0'),
            'x' if n != 0 => prefix = "0x",
            'X' if n != 0 => prefix = "0X",
            _ => {}
        }
    }
    format!("{prefix}{digits}")
}

/// `%f %F %e %E %g %G %a %A`.
fn float(x: f64, conv: char, flags: Flags, precision: Option<usize>) -> String {
    let upper = conv.is_ascii_uppercase();
    let s = sign(x.is_sign_negative(), flags);
    if x.is_nan() {
        return format!("{s}{}", if upper { "NAN" } else { "nan" });
    }
    if x.is_infinite() {
        return format!("{s}{}", if upper { "INF" } else { "inf" });
    }
    let x = x.abs();
    let body = match conv.to_ascii_lowercase() {
        'f' => fixed(x, precision.unwrap_or(6), flags.hash),
        'e' => exponent(x, precision.unwrap_or(6), flags.hash, upper),
        'g' => general(x, precision.unwrap_or(6), flags.hash, upper),
        _ => hex(x, precision, flags.hash, upper),
    };
    let body = match conv.to_ascii_lowercase() {
        'f' | 'g' if flags.group && !body.contains(['e', 'E']) => group(&body),
        _ => body,
    };
    format!("{s}{body}")
}

/// Commas between groups of three in the leading digits: `1234567.5`
/// becomes `1,234,567.5`.
fn group(number: &str) -> String {
    let end = number
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(number.len());
    let (digits, rest) = number.split_at(end);
    let mut out = String::with_capacity(number.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out.push_str(rest);
    out
}

fn fixed(x: f64, precision: usize, hash: bool) -> String {
    let mut s = format!("{x:.precision$}");
    if hash && precision == 0 {
        s.push('.');
    }
    s
}

/// `d.ddde+XX`, with at least two exponent digits.
fn exponent(x: f64, precision: usize, hash: bool, upper: bool) -> String {
    let s = format!("{x:.precision$e}");
    let (mantissa, exp) = s.split_once('e').expect("Rust's {:e} has an e");
    let exp: i32 = exp.parse().expect("an exponent");
    let mut mantissa = mantissa.to_string();
    if hash && precision == 0 {
        mantissa.push('.');
    }
    let e = if upper { 'E' } else { 'e' };
    let sign = if exp < 0 { '-' } else { '+' };
    format!("{mantissa}{e}{sign}{:02}", exp.unsigned_abs())
}

/// `%g`: `%e` or `%f`, whichever C's rule picks, without trailing zeros.
fn general(x: f64, precision: usize, hash: bool, upper: bool) -> String {
    let p = precision.max(1);
    let exp = if x == 0.0 {
        0
    } else {
        let s = format!("{x:.prec$e}", prec = p - 1);
        s.split_once('e')
            .expect("an e")
            .1
            .parse::<i64>()
            .expect("an exponent")
    };
    let mut s = if (p as i64) > exp && exp >= -4 {
        fixed(x, (p as i64 - 1 - exp) as usize, hash)
    } else {
        exponent(x, p - 1, hash, upper)
    };
    if !hash {
        let (mantissa, rest) = match s.find(['e', 'E']) {
            Some(i) => (s[..i].to_string(), s[i..].to_string()),
            None => (s.clone(), String::new()),
        };
        let mantissa = if mantissa.contains('.') {
            mantissa
                .trim_end_matches('0')
                .trim_end_matches('.')
                .to_string()
        } else {
            mantissa
        };
        s = format!("{mantissa}{rest}");
    }
    s
}

/// `%a`: hexadecimal floating point, as glibc writes it (`0x1.8p+1`).
fn hex(x: f64, precision: Option<usize>, hash: bool, upper: bool) -> String {
    let bits = x.to_bits();
    let raw_exp = ((bits >> 52) & 0x7ff) as i64;
    let mut mantissa = bits & ((1u64 << 52) - 1);
    let (mut lead, exp) = if x == 0.0 {
        (0u64, 0i64)
    } else if raw_exp == 0 {
        (0, -1022)
    } else {
        (1, raw_exp - 1023)
    };
    let mut digits = 13usize;
    if let Some(p) = precision
        && p < 13
    {
        // Round the 52 mantissa bits to 4*p bits, halves to even.
        let drop = (13 - p) * 4;
        let kept = mantissa >> drop;
        let rest = mantissa & ((1u64 << drop) - 1);
        let half = 1u64 << (drop - 1);
        let mut rounded = kept;
        // The last kept digit decides a tie; with no fraction digits left,
        // that is the leading digit.
        let odd = if p == 0 { lead & 1 == 1 } else { kept & 1 == 1 };
        if rest > half || (rest == half && odd) {
            rounded += 1;
        }
        if rounded >> (4 * p) != 0 {
            lead += 1;
            rounded &= (1u64 << (4 * p)) - 1;
        }
        mantissa = rounded;
        digits = p;
    }
    let mut frac = if digits == 0 {
        String::new()
    } else {
        format!("{mantissa:0digits$x}")
    };
    match precision {
        None => frac = frac.trim_end_matches('0').to_string(),
        Some(p) if p > 13 => frac.push_str(&"0".repeat(p - 13)),
        _ => {}
    }
    let point = if frac.is_empty() && !hash { "" } else { "." };
    let sign = if exp < 0 { '-' } else { '+' };
    let s = format!("0x{lead}{point}{frac}p{sign}{}", exp.unsigned_abs());
    if upper { s.to_uppercase() } else { s }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(format: &str, args: &[Value]) -> String {
        sprintf(format, args).unwrap()
    }

    #[test]
    fn integers_and_strings() {
        let s = |x: &str| Value::Str(x.into());
        assert_eq!(
            f(
                "%d|%5d|%-5d|%05d|%+d|% d",
                &[
                    Value::Int(42),
                    Value::Int(42),
                    Value::Int(42),
                    Value::Int(-42),
                    Value::Int(42),
                    Value::Int(42)
                ]
            ),
            "42|   42|42   |-0042|+42| 42"
        );
        assert_eq!(
            f(
                "%x %X %#x %o %#o %u",
                &[
                    Value::Int(255),
                    Value::Int(255),
                    Value::Int(255),
                    Value::Int(8),
                    Value::Int(8),
                    Value::Int(-1)
                ]
            ),
            "ff FF 0xff 10 010 18446744073709551615"
        );
        assert_eq!(
            f(
                "[%s] [%8s] [%-8s] [%.2s] [%c]",
                &[s("hi"), s("hi"), s("hi"), s("hello"), Value::Char('z')]
            ),
            "[hi] [      hi] [hi      ] [he] [z]"
        );
        assert_eq!(
            f(
                "%*d|%-*d|%.*f",
                &[
                    Value::Int(4),
                    Value::Int(7),
                    Value::Int(4),
                    Value::Int(7),
                    Value::Int(2),
                    Value::Float(1.23456)
                ]
            ),
            "   7|7   |1.23"
        );
        assert_eq!(
            f("%.0d|%.3d|100%%", &[Value::Int(0), Value::Int(7)]),
            "|007|100%"
        );
    }

    #[test]
    fn hole_formats() {
        let h = |f: &str, w| hole_format(f, w).map(|(c, _)| c);
        assert_eq!(h("F2", Some(8)), Ok("%8.2f".into()));
        assert_eq!(h("D3", Some(-5)), Ok("%-5.3d".into()));
        assert_eq!(h("X", None), Ok("%X".into()));
        assert_eq!(h("E3", None), Ok("%.3E".into()));
        assert_eq!(h("N2", None), Ok("%'.2f".into()));
        assert_eq!(h("F", None), Ok("%.2f".into()));
        assert_eq!(h("g", None), Ok("%g".into()));
        assert!(h("Q", None).unwrap_err().contains("unknown format"));
        assert!(h("F100", None).unwrap_err().contains("0 to 99"));
        assert_eq!(hole_format("D5", None).unwrap().1, Kind::Int);
    }

    #[test]
    fn thousands_separators() {
        let n = |x: i64| Value::Int(x);
        assert_eq!(
            f("%'d|%'d|%'d", &[n(1234567), n(-999), n(-1000)]),
            "1,234,567|-999|-1,000"
        );
        assert_eq!(
            f(
                "%'.2f|%'12.1f|%'g",
                &[
                    Value::Float(1234567.891),
                    Value::Float(-12345.0),
                    Value::Float(1234.5)
                ]
            ),
            "1,234,567.89|   -12,345.0|1,234.5"
        );
        assert_eq!(
            f("%'e|%'x", &[Value::Float(12345.0), n(1234567)]),
            "1.234500e+04|12d687"
        );
    }

    #[test]
    fn errors() {
        assert!(sprintf("%d", &[]).unwrap_err().contains("more values"));
        assert!(
            sprintf("%y", &[])
                .unwrap_err()
                .contains("unknown conversion")
        );
        assert!(sprintf("%", &[]).unwrap_err().contains("lone"));
    }

    /// C's own `snprintf`, for comparison.
    fn c_format(format: &str, arg: CArg) -> String {
        let fmt = std::ffi::CString::new(format).unwrap();
        let mut buf = vec![0u8; 512];
        let n = unsafe {
            match arg {
                CArg::Int(n) => libc::snprintf(buf.as_mut_ptr().cast(), buf.len(), fmt.as_ptr(), n),
                CArg::Float(x) => {
                    libc::snprintf(buf.as_mut_ptr().cast(), buf.len(), fmt.as_ptr(), x)
                }
            }
        };
        buf.truncate(n as usize);
        String::from_utf8(buf).unwrap()
    }

    #[derive(Clone, Copy)]
    enum CArg {
        Int(i64),
        Float(f64),
    }

    #[test]
    fn matches_the_c_library() {
        let ints = [
            0i64,
            1,
            -1,
            7,
            42,
            -42,
            255,
            1000,
            65535,
            -123456789,
            i64::MAX,
            i64::MIN,
        ];
        let floats = [
            0.0,
            -0.0,
            1.0,
            -1.5,
            0.5,
            0.125,
            0.375,
            2.5,
            std::f64::consts::PI,
            1e-5,
            1.5e-7,
            123456.789,
            1e20,
            1e-300,
            5e-324,
            1.7976931348623157e308,
            0.1,
            2.0 / 3.0,
            9.9999999,
            1e100,
            f64::INFINITY,
            -f64::INFINITY,
            f64::NAN,
            1024.0,
            0.0001234,
            100000.0,
            999999.5,
        ];
        let flag_sets = ["", "-", "+", " ", "#", "0", "-+", "+0", "#0", " 0", "-#"];
        let widths = ["", "1", "8", "20"];
        let precisions = ["", ".0", ".1", ".3", ".10", "."];
        let mut checked = 0;
        let mut mismatches: Vec<String> = Vec::new();
        for conv in ['d', 'i', 'u', 'o', 'x', 'X'] {
            for flags in flag_sets {
                for width in widths {
                    for precision in precisions {
                        let spine = format!("%{flags}{width}{precision}{conv}");
                        let c = format!("%{flags}{width}{precision}ll{conv}");
                        for n in ints {
                            assert_eq!(
                                f(&spine, &[Value::Int(n)]),
                                c_format(&c, CArg::Int(n)),
                                "{spine} with {n}"
                            );
                            checked += 1;
                        }
                    }
                }
            }
        }
        for conv in ['f', 'F', 'e', 'E', 'g', 'G', 'a', 'A'] {
            for flags in flag_sets {
                for width in widths {
                    for precision in precisions {
                        let spine = format!("%{flags}{width}{precision}{conv}");
                        for x in floats {
                            let (ours, c) = (
                                f(&spine, &[Value::Float(x)]),
                                c_format(&spine, CArg::Float(x)),
                            );
                            // glibc drops the zeros that `#` keeps when `%g`
                            // rounds up to a new power of ten (999999.5 gives
                            // "1.e+06"); Spine keeps them, as the C standard says.
                            let glibc_quirk =
                                flags.contains('#') && "gG".contains(conv) && x == 999999.5;
                            // Apple's C library writes NaN without the sign
                            // that `+` and ` ` ask for, and its `%a` writes
                            // subnormals normalized (`0x1p-1074`) and cuts
                            // hex digits without rounding. Spine writes them
                            // as glibc does.
                            let apple_quirk = cfg!(target_vendor = "apple")
                                && ((x.is_nan() && (flags.contains('+') || flags.contains(' ')))
                                    || "aA".contains(conv));
                            if ours != c && !glibc_quirk && !apple_quirk {
                                mismatches
                                    .push(format!("{spine} with {x:?}: spine {ours:?}, C {c:?}"));
                            }
                            checked += 1;
                        }
                    }
                }
            }
        }
        assert!(
            mismatches.is_empty(),
            "{} mismatches:\n{}",
            mismatches.len(),
            mismatches.join("\n")
        );
        assert!(checked > 30_000);
    }
}
