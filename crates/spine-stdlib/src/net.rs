//! TCP sockets and a small HTTP/1.1 client and server, without TLS.
//!
//! Every call that can wait on the network runs on a helper thread
//! ([`spinor::run_outside`]) while the calling spin is parked, so the other
//! spins keep running on the worker threads. While such a call is pending,
//! the runtime does not report a deadlock.
//!
//! Listening gives a channel: `tcp_listen` sends each new connection on it
//! as a `Socket`, and `http_listen` sends each request as an `HttpRequest`
//! that the program answers by sending an `HttpResponse` on its `reply`
//! channel. Closing the channel stops the listener.
//!
//! Errors throw `Error` with area `"net"` (sockets) or `"http"`. An HTTP
//! status such as 404 is not an error: it is the response's `status`.

use std::collections::BTreeMap;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use spine::native::{Ctx, Library, NativeError};
use spine::value::{Handle, Key, StructInfo, Value};
use spinor::{Chan, run_outside};

type Result = std::result::Result<Value, NativeError>;

/// Largest request or response head (request line and headers).
const MAX_HEAD: usize = 64 * 1024;
/// Largest body the server and client accept.
const MAX_BODY: usize = 64 * 1024 * 1024;
/// How long an idle listener waits between looks for a new connection.
const ACCEPT_POLL: Duration = Duration::from_millis(5);
/// How long a client or server waits for the other side before giving up.
const IO_TIMEOUT: Duration = Duration::from_secs(60);

const PRELUDE: &str = r#"
// A response: what `http_get` and `http_post` return, and what a server
// sends on a request's `reply` channel.
struct HttpResponse {
    int status;
    dict string string headers;
    string body;
}

// A request that `http_listen` received. Header names are lowercase.
// Answer it by sending an HttpResponse on `reply`.
struct HttpRequest {
    string method;
    string path;
    dict string string headers;
    string body;
    chan HttpResponse reply;
}
"#;

fn net_error(msg: impl Into<String>) -> NativeError {
    NativeError::new("net", msg)
}

fn http_error(msg: impl Into<String>) -> NativeError {
    NativeError::new("http", msg)
}

fn text(v: &Value) -> &str {
    match v {
        Value::Str(s) => s,
        other => unreachable!("expected a string, got a {}", other.type_name()),
    }
}

fn int(v: &Value) -> i64 {
    match v {
        Value::Int(n) => *n,
        other => unreachable!("expected an int, got a {}", other.type_name()),
    }
}

fn string(s: impl Into<Arc<str>>) -> Value {
    Value::Str(s.into())
}

/// Bytes from the network as text. Invalid UTF-8 becomes U+FFFD.
fn bytes_text(bytes: &[u8]) -> Value {
    string(String::from_utf8_lossy(bytes).as_ref())
}

/// The struct type `name` from the library's prelude, to build values in
/// spins that have no `Ctx`.
fn struct_info(ctx: &Ctx, name: &str) -> Arc<StructInfo> {
    match ctx.new_struct(name, Vec::new()) {
        Value::Struct(info, _) => info,
        _ => unreachable!("new_struct makes a struct"),
    }
}

/// `":8080"` means every interface, as in Go.
fn listen_address(address: &str) -> String {
    if address.starts_with(':') {
        format!("0.0.0.0{address}")
    } else {
        address.to_string()
    }
}

// Sockets.

/// What a `Socket` handle holds. Reads and writes have their own locks,
/// so one spin can read while another writes; `ctl` closes the socket
/// without waiting for either.
struct Socket {
    reader: Mutex<BufReader<TcpStream>>,
    writer: Mutex<TcpStream>,
    ctl: TcpStream,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn socket_handle(stream: TcpStream) -> io::Result<Value> {
    let writer = stream.try_clone()?;
    let ctl = stream.try_clone()?;
    Ok(Value::Handle(Handle::new(
        "Socket",
        Socket {
            reader: Mutex::new(BufReader::new(stream)),
            writer: Mutex::new(writer),
            ctl,
        },
    )))
}

fn handle(v: &Value) -> Handle {
    match v {
        Value::Handle(h) => h.clone(),
        other => unreachable!("expected a Socket, got a {}", other.type_name()),
    }
}

fn socket(h: &Handle) -> &Socket {
    h.get::<Socket>().expect("a Socket handle holds a Socket")
}

fn tcp_connect(_: &mut Ctx, args: Vec<Value>) -> Result {
    let host = text(&args[0]).to_string();
    let port = int(&args[1]);
    let Ok(port) = u16::try_from(port) else {
        return Err(net_error(format!("tcp_connect: bad port {port}")));
    };
    run_outside(move || {
        let stream = TcpStream::connect((host.as_str(), port))
            .map_err(|e| net_error(format!("cannot connect to {host}:{port}: {e}")))?;
        socket_handle(stream).map_err(|e| net_error(format!("cannot use the socket: {e}")))
    })
}

/// Wait for the next connection, or `None` once `until_closed` is closed.
/// The listener does not block, so a closed channel is noticed soon.
fn accept(listener: &TcpListener, until_closed: &Chan<Value>) -> Option<TcpStream> {
    loop {
        if until_closed.is_closed() {
            return None;
        }
        match listener.accept() {
            Ok((stream, _)) => {
                if stream.set_nonblocking(false).is_ok() {
                    return Some(stream);
                }
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => thread::sleep(ACCEPT_POLL),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            // Out of file descriptors and the like: wait and try again.
            Err(_) => thread::sleep(ACCEPT_POLL * 10),
        }
    }
}

/// Bind `address` and start a spin that hands each new connection to
/// `on_connection`, until the returned channel is closed or
/// `on_connection` returns false.
fn listen(
    address: &str,
    name: &str,
    error: fn(String) -> NativeError,
    on_connection: impl Fn(&Chan<Value>, TcpStream) -> bool + Send + 'static,
) -> std::result::Result<Chan<Value>, NativeError> {
    let address = listen_address(address);
    let listener = TcpListener::bind(&address)
        .and_then(|l| l.set_nonblocking(true).map(|_| l))
        .map_err(|e| error(format!("{name}: cannot listen on {address}: {e}")))?;
    let listener = Arc::new(listener);
    let conns: Chan<Value> = Chan::new(0);
    let out = conns.clone();
    spinor::spin(move || {
        loop {
            let (l, c) = (Arc::clone(&listener), out.clone());
            let Some(stream) = run_outside(move || accept(&l, &c)) else {
                return;
            };
            if !on_connection(&out, stream) {
                return;
            }
        }
    });
    Ok(conns)
}

fn tcp_listen(_: &mut Ctx, args: Vec<Value>) -> Result {
    let conns = listen(text(&args[0]), "tcp_listen", net_error, |conns, stream| {
        match socket_handle(stream) {
            // A send on a closed channel means the program stopped listening.
            Ok(sock) => conns.send(sock).is_ok(),
            Err(_) => true,
        }
    })?;
    Ok(Value::Chan(conns))
}

fn sock_read(_: &mut Ctx, args: Vec<Value>) -> Result {
    let h = handle(&args[0]);
    let max = int(&args[1]);
    if max <= 0 {
        return Err(net_error(format!(
            "sock_read needs a size above 0, not {max}"
        )));
    }
    let max = (max as usize).min(MAX_BODY);
    run_outside(move || {
        let mut reader = lock(&socket(&h).reader);
        let mut bytes = Vec::new();
        let got = (&mut *reader)
            .take(max as u64)
            .read_to_end_once(&mut bytes)
            .map_err(|e| net_error(format!("sock_read: {e}")))?;
        if got > 0 {
            finish_char(&mut reader, &mut bytes);
        }
        Ok(bytes_text(&bytes))
    })
}

/// One `read` call into `bytes`, like C's `read`: it returns what has
/// arrived, up to the limit, and 0 at the end.
trait ReadOnce {
    fn read_to_end_once(&mut self, bytes: &mut Vec<u8>) -> io::Result<usize>;
}

impl<R: Read> ReadOnce for R {
    fn read_to_end_once(&mut self, bytes: &mut Vec<u8>) -> io::Result<usize> {
        let mut chunk = [0u8; 16 * 1024];
        loop {
            match self.read(&mut chunk) {
                Ok(n) => {
                    bytes.extend_from_slice(&chunk[..n]);
                    return Ok(n);
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
    }
}

/// If `bytes` ends in the middle of a UTF-8 character, read the rest of
/// it, so a character is never split between two reads.
fn finish_char(reader: &mut BufReader<TcpStream>, bytes: &mut Vec<u8>) {
    for _ in 0..3 {
        match std::str::from_utf8(bytes) {
            Err(e) if e.error_len().is_none() => {
                let mut one = [0u8; 1];
                match reader.read(&mut one) {
                    Ok(1) => bytes.push(one[0]),
                    _ => return,
                }
            }
            _ => return,
        }
    }
}

fn sock_readline(_: &mut Ctx, args: Vec<Value>) -> Result {
    let h = handle(&args[0]);
    run_outside(move || {
        let mut reader = lock(&socket(&h).reader);
        let mut line = Vec::new();
        (&mut *reader)
            .take(MAX_BODY as u64)
            .read_until(b'\n', &mut line)
            .map_err(|e| net_error(format!("sock_readline: {e}")))?;
        Ok(if line.is_empty() {
            Value::Nil
        } else {
            bytes_text(&line)
        })
    })
}

fn sock_write(_: &mut Ctx, args: Vec<Value>) -> Result {
    let h = handle(&args[0]);
    let data = text(&args[1]).to_string();
    run_outside(move || {
        let mut writer = lock(&socket(&h).writer);
        writer
            .write_all(data.as_bytes())
            .and_then(|_| writer.flush())
            .map_err(|e| net_error(format!("sock_write: {e}")))?;
        Ok(Value::Int(data.len() as i64))
    })
}

fn sock_close(_: &mut Ctx, args: Vec<Value>) -> Result {
    let h = handle(&args[0]);
    // Already closed, or closed by the other side: nothing to do.
    let _ = socket(&h).ctl.shutdown(Shutdown::Both);
    Ok(Value::Bool(false))
}

// HTTP messages.

/// A request line or status line, and the headers after it.
struct Head {
    first: String,
    headers: Vec<(String, String)>,
}

impl Head {
    fn get(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

/// Read a head up to its empty line. `None` when the stream ends first
/// with nothing read.
fn read_head(reader: &mut impl BufRead) -> io::Result<Option<Head>> {
    let mut lines = Vec::new();
    let mut size = 0;
    loop {
        let mut line = Vec::new();
        let n = reader
            .by_ref()
            .take(MAX_HEAD as u64)
            .read_until(b'\n', &mut line)?;
        if n == 0 {
            if lines.is_empty() {
                return Ok(None);
            }
            return Err(bad("the message ended inside its headers"));
        }
        size += n;
        if size > MAX_HEAD {
            return Err(bad("the headers are too long"));
        }
        let line = String::from_utf8_lossy(&line)
            .trim_end_matches(['\r', '\n'])
            .to_string();
        if line.is_empty() {
            if lines.is_empty() {
                continue; // a stray empty line before the message
            }
            break;
        }
        lines.push(line);
    }
    let first = lines.remove(0);
    let mut headers = Vec::new();
    for line in lines {
        let Some((name, value)) = line.split_once(':') else {
            return Err(bad(&format!("a header line has no colon: {line}")));
        };
        headers.push((name.trim().to_string(), value.trim().to_string()));
    }
    Ok(Some(Head { first, headers }))
}

fn bad(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg.to_string())
}

/// Read a body framed by `Content-Length`, by chunks, or (for a response
/// only) by the end of the stream.
fn read_body(reader: &mut impl BufRead, head: &Head, until_eof: bool) -> io::Result<Vec<u8>> {
    let chunked = head
        .get("transfer-encoding")
        .is_some_and(|t| t.to_ascii_lowercase().contains("chunked"));
    if chunked {
        return read_chunked(reader);
    }
    if let Some(len) = head.get("content-length") {
        let len: usize = len
            .trim()
            .parse()
            .map_err(|_| bad(&format!("bad Content-Length: {len}")))?;
        if len > MAX_BODY {
            return Err(bad("the body is too large"));
        }
        let mut body = vec![0; len];
        reader.read_exact(&mut body)?;
        return Ok(body);
    }
    let mut body = Vec::new();
    if until_eof {
        reader.take(MAX_BODY as u64 + 1).read_to_end(&mut body)?;
        if body.len() > MAX_BODY {
            return Err(bad("the body is too large"));
        }
    }
    Ok(body)
}

fn read_chunked(reader: &mut impl BufRead) -> io::Result<Vec<u8>> {
    let mut body = Vec::new();
    loop {
        let mut line = String::new();
        reader.by_ref().take(1024).read_line(&mut line)?;
        let size = line.trim().split(';').next().unwrap_or("");
        let size = usize::from_str_radix(size.trim(), 16)
            .map_err(|_| bad(&format!("bad chunk size: {}", line.trim())))?;
        if size == 0 {
            // Skip any trailer headers up to the empty line.
            loop {
                let mut t = String::new();
                if reader.by_ref().take(MAX_HEAD as u64).read_line(&mut t)? == 0
                    || t.trim().is_empty()
                {
                    return Ok(body);
                }
            }
        }
        if body.len() + size > MAX_BODY {
            return Err(bad("the body is too large"));
        }
        let start = body.len();
        body.resize(start + size, 0);
        reader.read_exact(&mut body[start..])?;
        let mut crlf = String::new();
        reader.by_ref().take(2).read_line(&mut crlf)?;
    }
}

/// Header names in a dict, lowercase, with repeated headers joined by
/// `", "` as RFC 9110 allows.
fn headers_dict(headers: &[(String, String)]) -> Value {
    let mut map: BTreeMap<Key, Value> = BTreeMap::new();
    for (name, value) in headers {
        let key = Key(string(name.to_ascii_lowercase()));
        let joined = match map.get(&key) {
            Some(Value::Str(old)) => format!("{old}, {value}"),
            _ => value.clone(),
        };
        map.insert(key, string(joined));
    }
    Value::Dict(Arc::new(map))
}

/// The pairs of a `dict string string`, in the dict's order.
fn dict_pairs(v: &Value) -> Vec<(String, String)> {
    match v {
        Value::Dict(d) => d
            .iter()
            .map(|(k, v)| (k.0.to_string(), v.to_string()))
            .collect(),
        _ => Vec::new(),
    }
}

fn reason(status: i64) -> &'static str {
    match status {
        100 => "Continue",
        200 => "OK",
        201 => "Created",
        202 => "Accepted",
        204 => "No Content",
        301 => "Moved Permanently",
        302 => "Found",
        303 => "See Other",
        304 => "Not Modified",
        307 => "Temporary Redirect",
        308 => "Permanent Redirect",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        413 => "Content Too Large",
        418 => "I'm a teapot",
        429 => "Too Many Requests",
        500 => "Internal Server Error",
        501 => "Not Implemented",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        _ => "",
    }
}

// The HTTP client.

/// A response's status, headers and body.
type Answer = (i64, Vec<(String, String)>, Vec<u8>);

/// The parts of an `http://` URL.
#[derive(Debug)]
struct Url {
    host: String,
    port: u16,
    /// `host` or `host:port`, for the `Host` header.
    authority: String,
    /// The path and query, starting with `/`.
    target: String,
}

fn parse_url(url: &str) -> std::result::Result<Url, String> {
    let rest = if let Some(rest) = url.strip_prefix("http://") {
        rest
    } else if url.starts_with("https://") {
        return Err(format!(
            "{url}: https is not supported, only http (Spine has no TLS)"
        ));
    } else {
        return Err(format!("{url}: the URL must start with http://"));
    };
    let (authority, target) = match rest.find(['/', '?']) {
        Some(i) if rest.as_bytes()[i] == b'/' => (&rest[..i], rest[i..].to_string()),
        Some(i) => (&rest[..i], format!("/{}", &rest[i..])),
        None => (rest, "/".to_string()),
    };
    let target = target.split('#').next().unwrap_or("/").to_string();
    if authority.contains('@') {
        return Err(format!("{url}: user names in URLs are not supported"));
    }
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) if !host.ends_with(']') || authority.starts_with('[') => {
            let port: u16 = port
                .parse()
                .map_err(|_| format!("{url}: bad port {port}"))?;
            (host, port)
        }
        _ => (authority, 80),
    };
    let host = host.trim_start_matches('[').trim_end_matches(']');
    if host.is_empty() {
        return Err(format!("{url}: the URL has no host"));
    }
    Ok(Url {
        host: host.to_string(),
        port,
        authority: authority.to_string(),
        target,
    })
}

fn http_request(
    method: &str,
    url: &str,
    content_type: Option<&str>,
    body: &str,
) -> std::result::Result<Answer, String> {
    let u = parse_url(url)?;
    let addr = (u.host.as_str(), u.port)
        .to_socket_addrs()
        .map_err(|e| format!("cannot find {}: {e}", u.host))?
        .next()
        .ok_or_else(|| format!("cannot find {}", u.host))?;
    let stream = TcpStream::connect_timeout(&addr, IO_TIMEOUT)
        .map_err(|e| format!("cannot connect to {}: {e}", u.authority))?;
    let _ = stream.set_read_timeout(Some(IO_TIMEOUT));
    let _ = stream.set_write_timeout(Some(IO_TIMEOUT));

    let mut head = format!(
        "{method} {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: spine\r\nAccept-Encoding: identity\r\nConnection: close\r\n",
        u.target, u.authority
    );
    if let Some(ct) = content_type {
        head.push_str(&format!(
            "Content-Type: {ct}\r\nContent-Length: {}\r\n",
            body.len()
        ));
    }
    head.push_str("\r\n");
    let mut writer = &stream;
    writer
        .write_all(head.as_bytes())
        .and_then(|_| writer.write_all(body.as_bytes()))
        .and_then(|_| writer.flush())
        .map_err(|e| format!("cannot send the request to {}: {e}", u.authority))?;

    let mut reader = BufReader::new(&stream);
    let failed = |e: io::Error| format!("bad response from {}: {e}", u.authority);
    loop {
        let head = read_head(&mut reader)
            .map_err(failed)?
            .ok_or_else(|| format!("{} closed the connection without a response", u.authority))?;
        let mut parts = head.first.split_whitespace();
        let version = parts.next().unwrap_or("");
        let status: i64 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
        if !version.starts_with("HTTP/") || !(100..=999).contains(&status) {
            return Err(format!(
                "bad response from {}: the status line is {:?}",
                u.authority, head.first
            ));
        }
        // 1xx responses come before the real one.
        if (100..200).contains(&status) {
            continue;
        }
        let no_body = status == 204 || status == 304;
        let body = if no_body {
            Vec::new()
        } else {
            read_body(&mut reader, &head, true).map_err(failed)?
        };
        return Ok((status, head.headers, body));
    }
}

fn response_value(
    info: Arc<StructInfo>,
    status: i64,
    headers: &[(String, String)],
    body: &[u8],
) -> Value {
    Value::Struct(
        info,
        vec![Value::Int(status), headers_dict(headers), bytes_text(body)],
    )
}

fn http_get(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    let info = struct_info(ctx, "HttpResponse");
    let url = text(&args[0]).to_string();
    let (status, headers, body) =
        run_outside(move || http_request("GET", &url, None, "")).map_err(http_error)?;
    Ok(response_value(info, status, &headers, &body))
}

fn http_post(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    let info = struct_info(ctx, "HttpResponse");
    let url = text(&args[0]).to_string();
    let content_type = text(&args[1]).to_string();
    let body = text(&args[2]).to_string();
    let (status, headers, body) =
        run_outside(move || http_request("POST", &url, Some(&content_type), &body))
            .map_err(http_error)?;
    Ok(response_value(info, status, &headers, &body))
}

// The HTTP server.

/// A request read from a connection.
struct Incoming {
    method: String,
    target: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

fn read_request(stream: &TcpStream) -> std::result::Result<Option<Incoming>, (i64, String)> {
    let _ = stream.set_read_timeout(Some(IO_TIMEOUT));
    let mut reader = BufReader::new(stream);
    let head = match read_head(&mut reader) {
        Ok(Some(head)) => head,
        Ok(None) => return Ok(None),
        Err(e) => return Err((400, e.to_string())),
    };
    let parts: Vec<&str> = head.first.split_whitespace().collect();
    if parts.len() != 3 || !parts[2].starts_with("HTTP/1.") {
        return Err((400, format!("bad request line: {}", head.first)));
    }
    if head
        .get("expect")
        .is_some_and(|e| e.eq_ignore_ascii_case("100-continue"))
    {
        let mut w = stream;
        let _ = w.write_all(b"HTTP/1.1 100 Continue\r\n\r\n");
    }
    let body = read_body(&mut reader, &head, false).map_err(|e| (400, e.to_string()))?;
    Ok(Some(Incoming {
        method: parts[0].to_string(),
        target: parts[1].to_string(),
        headers: head.headers,
        body,
    }))
}

fn write_response(stream: &TcpStream, status: i64, headers: &[(String, String)], body: &str) {
    let status = if (100..=999).contains(&status) {
        status
    } else {
        500
    };
    let mut out = format!("HTTP/1.1 {status} {}\r\n", reason(status));
    let has = |name: &str| headers.iter().any(|(n, _)| n.eq_ignore_ascii_case(name));
    for (name, value) in headers {
        // The server decides how the body is framed and that the
        // connection closes.
        if ["content-length", "transfer-encoding", "connection"]
            .iter()
            .any(|h| name.eq_ignore_ascii_case(h))
        {
            continue;
        }
        // A line break in a header would let a value add headers of its own.
        if name.contains(['\r', '\n', ':']) || value.contains(['\r', '\n']) {
            continue;
        }
        out.push_str(&format!("{name}: {value}\r\n"));
    }
    if !has("content-type") {
        out.push_str("Content-Type: text/plain; charset=utf-8\r\n");
    }
    out.push_str(&format!(
        "Content-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    ));
    let _ = stream.set_write_timeout(Some(IO_TIMEOUT));
    let mut w = stream;
    let _ = w
        .write_all(out.as_bytes())
        .and_then(|_| w.write_all(body.as_bytes()))
        .and_then(|_| w.flush());
    let _ = stream.shutdown(Shutdown::Write);
    // Read what the client still sends, so closing does not reset the
    // connection before it has read the response.
    let _ = stream.set_read_timeout(Some(Duration::from_millis(200)));
    let mut sink = [0u8; 1024];
    let mut r = stream;
    while matches!(r.read(&mut sink), Ok(n) if n > 0) {}
}

/// Serve one connection: read the request, hand it to the program, wait
/// for its reply and write it. Runs in a spin of its own.
fn serve(stream: TcpStream, requests: Chan<Value>, request_info: Arc<StructInfo>) {
    let stream = Arc::new(stream);
    let s = Arc::clone(&stream);
    let incoming = run_outside(move || read_request(&s));
    let incoming = match incoming {
        Ok(Some(incoming)) => incoming,
        Ok(None) => return,
        Err((status, msg)) => {
            run_outside(move || write_response(&stream, status, &[], &format!("{msg}\n")));
            return;
        }
    };
    let reply: Chan<Value> = Chan::new(1);
    let request = Value::Struct(
        request_info,
        vec![
            string(incoming.method),
            string(incoming.target),
            headers_dict(&incoming.headers),
            bytes_text(&incoming.body),
            Value::Chan(reply.clone()),
        ],
    );
    let (status, headers, body) = if requests.send(request).is_err() {
        (503, Vec::new(), "the server is stopping\n".to_string())
    } else {
        match reply.recv() {
            Some(Value::Struct(_, fields)) if fields.len() == 3 => (
                int(&fields[0]),
                dict_pairs(&fields[1]),
                text(&fields[2]).to_string(),
            ),
            // The program closed `reply` without answering.
            _ => (500, Vec::new(), "no response\n".to_string()),
        }
    };
    run_outside(move || write_response(&stream, status, &headers, &body));
}

fn http_listen(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    let info = struct_info(ctx, "HttpRequest");
    let requests = listen(
        text(&args[0]),
        "http_listen",
        http_error,
        move |requests, stream| {
            let (requests, info) = (requests.clone(), Arc::clone(&info));
            spinor::spin(move || serve(stream, requests, info));
            true
        },
    )?;
    Ok(Value::Chan(requests))
}

// URL encoding, as PHP's urlencode and urldecode.

fn urlencode(_: &mut Ctx, args: Vec<Value>) -> Result {
    let mut out = String::new();
    for b in text(&args[0]).bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => out.push(b as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    Ok(string(out))
}

fn urldecode(_: &mut Ctx, args: Vec<Value>) -> Result {
    let s = text(&args[0]).as_bytes();
    let mut out = Vec::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        match s[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < s.len() => {
                let hex = std::str::from_utf8(&s[i + 1..i + 3]).ok();
                match hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                    Some(b) => {
                        out.push(b);
                        i += 2;
                    }
                    None => out.push(b'%'),
                }
            }
            b => out.push(b),
        }
        i += 1;
    }
    Ok(bytes_text(&out))
}

pub fn add(lib: &mut Library) {
    lib.handle("Socket")
        .prelude(PRELUDE)
        .func("tcp_connect(host string, port int) Socket", tcp_connect)
        .func("tcp_listen(address string) chan Socket", tcp_listen)
        .func("sock_read(s Socket, max int) string", sock_read)
        .func("sock_readline(s Socket) string?", sock_readline)
        .func("sock_write(s Socket, data string) int", sock_write)
        .func("sock_close(s Socket)", sock_close)
        .func("http_get(url string) HttpResponse", http_get)
        .func(
            "http_post(url string, content_type string, body string) HttpResponse",
            http_post,
        )
        .func("http_listen(address string) chan HttpRequest", http_listen)
        .func("urlencode(s string) string", urlencode)
        .func("urldecode(s string) string", urldecode);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls() {
        let u = parse_url("http://example.com").unwrap();
        assert_eq!(
            (u.host.as_str(), u.port, u.target.as_str()),
            ("example.com", 80, "/")
        );
        let u = parse_url("http://127.0.0.1:8080/a/b?x=1#top").unwrap();
        assert_eq!((u.host.as_str(), u.port), ("127.0.0.1", 8080));
        assert_eq!(u.target, "/a/b?x=1");
        assert_eq!(u.authority, "127.0.0.1:8080");
        let u = parse_url("http://h?q=1").unwrap();
        assert_eq!(u.target, "/?q=1");
        let u = parse_url("http://[::1]:9000/").unwrap();
        assert_eq!((u.host.as_str(), u.port), ("::1", 9000));
        assert!(
            parse_url("https://example.com")
                .unwrap_err()
                .contains("TLS")
        );
        assert!(parse_url("ftp://x").is_err());
        assert!(parse_url("http://h:port/").is_err());
        assert!(parse_url("http:///x").is_err());
    }

    #[test]
    fn chunked_bodies() {
        let raw = b"4\r\nWiki\r\n5;x=1\r\npedia\r\n0\r\nTrailer: y\r\n\r\n";
        let body = read_chunked(&mut &raw[..]).unwrap();
        assert_eq!(body, b"Wikipedia");
    }

    #[test]
    fn heads() {
        let raw = b"\r\nGET /x HTTP/1.1\r\nHost: a\r\nX-A: 1\r\nx-a: 2\r\n\r\nrest";
        let mut r = &raw[..];
        let head = read_head(&mut r).unwrap().unwrap();
        assert_eq!(head.first, "GET /x HTTP/1.1");
        assert_eq!(head.get("HOST"), Some("a"));
        assert_eq!(r, b"rest");
        match headers_dict(&head.headers) {
            Value::Dict(d) => assert_eq!(d[&Key(string("x-a"))].to_string(), "1, 2"),
            _ => unreachable!(),
        }
        assert!(read_head(&mut &b""[..]).unwrap().is_none());
        assert!(read_head(&mut &b"GET / HTTP/1.1\r\nno colon\r\n\r\n"[..]).is_err());
    }
}
