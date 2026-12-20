//! URLs, base64 and hashes, from established crates: url (WHATWG URL
//! parsing), percent-encoding and form_urlencoded, base64, md-5 and sha2.

use base64::Engine;
use base64::engine::general_purpose::{
    STANDARD, STANDARD_NO_PAD_INDIFFERENT, URL_SAFE_NO_PAD_INDIFFERENT,
};
use md5::Md5;
use sha2::{Digest, Sha256};
use spine::native::{Ctx, Library, NativeError};
use spine::value::Value;

use crate::http::{byte_list, dict, list_bytes, string, text};

type Result = std::result::Result<Value, NativeError>;

const PRELUDE: &str = r#"
// The parts of a URL, from url_parse. `port` is the one written, or the
// scheme's usual one (80 for http, 443 for https), or 0. `params` is the
// query decoded, as a dict.
struct Url {
    string scheme;
    string user;
    string password;
    string host;
    int port;
    string path;
    string query;
    string fragment;
    dict string string params;
}
"#;

// URLs.

fn url_value(ctx: &Ctx, u: &url::Url) -> Value {
    let params = u
        .query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect::<Vec<_>>();
    ctx.new_struct(
        "Url",
        vec![
            string(u.scheme()),
            string(
                percent_encoding::percent_decode_str(u.username())
                    .decode_utf8_lossy()
                    .as_ref(),
            ),
            string(
                percent_encoding::percent_decode_str(u.password().unwrap_or(""))
                    .decode_utf8_lossy()
                    .as_ref(),
            ),
            string(u.host_str().unwrap_or("")),
            Value::Int(u.port_or_known_default().map_or(0, i64::from)),
            string(u.path()),
            string(u.query().unwrap_or("")),
            string(u.fragment().unwrap_or("")),
            dict(params),
        ],
    )
}

fn url_parse(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    let s = text(&args[0]);
    let u = url::Url::parse(s)
        .map_err(|e| NativeError::new("url", format!("{s:?} is not a URL: {e}")))?;
    Ok(url_value(ctx, &u))
}

/// `url_join(base, ref)`: `ref` read relative to `base`, as a browser
/// follows a link: `url_join("http://a.com/x/y", "../z")` is
/// `"http://a.com/z"`.
fn url_join(_: &mut Ctx, args: Vec<Value>) -> Result {
    let (base, rel) = (text(&args[0]), text(&args[1]));
    let base = url::Url::parse(base)
        .map_err(|e| NativeError::new("url", format!("{base:?} is not a URL: {e}")))?;
    let joined = base
        .join(rel)
        .map_err(|e| NativeError::new("url", format!("cannot join {rel:?}: {e}")))?;
    Ok(string(joined.as_str()))
}

/// PHP's urlencode: letters, digits and `-_.` stay; a space becomes `+`;
/// every other byte becomes `%XX`.
fn urlencode(_: &mut Ctx, args: Vec<Value>) -> Result {
    let encoded: String = form_urlencoded::byte_serialize(text(&args[0]).as_bytes()).collect();
    // form_urlencoded also keeps `*`, which PHP encodes.
    Ok(string(encoded.replace('*', "%2A")))
}

/// PHP's urldecode: `+` is a space, `%XX` a byte; a `%` not followed by
/// two hex digits stays as it is.
fn urldecode(_: &mut Ctx, args: Vec<Value>) -> Result {
    let plus = text(&args[0]).replace('+', " ");
    let decoded = percent_encoding::percent_decode_str(&plus).decode_utf8_lossy();
    Ok(string(decoded.as_ref()))
}

// Base64.

fn decode64(s: &str, name: &str) -> std::result::Result<Vec<u8>, NativeError> {
    let s: String = s.chars().filter(|c| !c.is_ascii_whitespace()).collect();
    STANDARD_NO_PAD_INDIFFERENT
        .decode(&s)
        .or_else(|_| URL_SAFE_NO_PAD_INDIFFERENT.decode(&s))
        .map_err(|e| NativeError::new("base64", format!("{name}: not base64: {e}")))
}

fn base64_encode(_: &mut Ctx, args: Vec<Value>) -> Result {
    Ok(string(STANDARD.encode(text(&args[0]))))
}

fn base64_decode(_: &mut Ctx, args: Vec<Value>) -> Result {
    let bytes = decode64(text(&args[0]), "base64_decode")?;
    let s = String::from_utf8(bytes).map_err(|_| {
        NativeError::new(
            "base64",
            "base64_decode: the bytes are not UTF-8 text; use base64_decode_bytes",
        )
    })?;
    Ok(string(s))
}

fn base64_encode_bytes(_: &mut Ctx, args: Vec<Value>) -> Result {
    let bytes =
        list_bytes(&args[0], "base64_encode_bytes").map_err(|e| NativeError::new("base64", e))?;
    Ok(string(STANDARD.encode(bytes)))
}

fn base64_decode_bytes(_: &mut Ctx, args: Vec<Value>) -> Result {
    Ok(byte_list(&decode64(text(&args[0]), "base64_decode_bytes")?))
}

// Hashes, as lowercase hex.

fn hex(bytes: &[u8]) -> Value {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push_str(&format!("{b:02x}"));
    }
    string(s)
}

fn md5(_: &mut Ctx, args: Vec<Value>) -> Result {
    Ok(hex(&Md5::digest(text(&args[0]).as_bytes())))
}

fn sha256(_: &mut Ctx, args: Vec<Value>) -> Result {
    Ok(hex(&Sha256::digest(text(&args[0]).as_bytes())))
}

pub fn add(lib: &mut Library) {
    lib.prelude(PRELUDE)
        .func("url_parse(s string) Url", url_parse)
        .func("url_join(base string, ref string) string", url_join)
        .func("urlencode(s string) string", urlencode)
        .func("urldecode(s string) string", urldecode)
        .func("base64_encode(s string) string", base64_encode)
        .func("base64_decode(s string) string", base64_decode)
        .func(
            "base64_encode_bytes(bytes list int) string",
            base64_encode_bytes,
        )
        .func(
            "base64_decode_bytes(s string) list int",
            base64_decode_bytes,
        )
        .func("md5(s string) string", md5)
        .func("sha256(s string) string", sha256);
}
