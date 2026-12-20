//! Raw TCP sockets, on tokio through the bridge (see `bridge.rs`).
//!
//! - `sock_read(s, max)` returns what has arrived, 1 to `max` bytes, as
//!   soon as anything arrives (a partial read), or `""` at the end of the
//!   stream. A read never splits a UTF-8 character.
//! - `sock_readline(s)` returns one line with its newline, or `nil` at the
//!   end, like `fgets`. A last line without a newline comes as it is.
//! - `sock_write(s, data)` sends all of `data` before it returns.
//! - `sock_timeout(s, ms)` gives every later read and write a deadline:
//!   one that takes longer throws a `"net"` error that says it timed out.
//!   `0` means no deadline, the default.
//! - `sock_close(s)` closes both directions, and wakes a read waiting on
//!   the socket in another spin, which then sees the end of the stream.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use spine::native::{Ctx, Library, NativeError};
use spine::value::{Handle, Value};
use spinor::Chan;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Mutex, mpsc, watch};

use crate::bridge::{self, Source};
use crate::http::{int, listen_address, string, text};

type Result = std::result::Result<Value, NativeError>;

fn fail(msg: impl Into<String>) -> NativeError {
    NativeError::new("net", msg)
}

/// What a `Socket` handle holds. Reading and writing have their own
/// locks, so one spin can read while another writes.
struct Socket {
    reader: Mutex<BufReader<OwnedReadHalf>>,
    writer: Mutex<OwnedWriteHalf>,
    timeout_ms: AtomicU64,
    closed: watch::Sender<bool>,
}

fn socket_value(stream: TcpStream) -> Value {
    let _ = stream.set_nodelay(true);
    let (r, w) = stream.into_split();
    let (closed, _) = watch::channel(false);
    Value::Handle(Handle::new(
        "Socket",
        Arc::new(Socket {
            reader: Mutex::new(BufReader::new(r)),
            writer: Mutex::new(w),
            timeout_ms: AtomicU64::new(0),
            closed,
        }),
    ))
}

fn socket(v: &Value) -> Arc<Socket> {
    match v {
        Value::Handle(h) => Arc::clone(
            h.get::<Arc<Socket>>()
                .expect("a Socket handle holds a Socket"),
        ),
        other => unreachable!("expected a Socket, got a {}", other.type_name()),
    }
}

/// Run a socket operation with the socket's deadline, stopping early (with
/// `on_close`) if the socket is closed meanwhile.
fn run<T, F>(
    s: &Socket,
    name: &'static str,
    on_close: T,
    op: F,
) -> std::result::Result<T, NativeError>
where
    T: Send + 'static,
    F: std::future::Future<Output = std::io::Result<T>> + Send + 'static,
{
    let ms = s.timeout_ms.load(Ordering::Relaxed);
    let mut closed = s.closed.subscribe();
    bridge::wait(async move {
        if *closed.borrow() {
            return Ok(on_close);
        }
        let op = async {
            tokio::select! {
                r = op => r,
                _ = closed.wait_for(|c| *c) => Ok(on_close),
            }
        };
        if ms == 0 {
            return op.await.map_err(|e| format!("{name}: {e}"));
        }
        match tokio::time::timeout(Duration::from_millis(ms), op).await {
            Ok(r) => r.map_err(|e| format!("{name}: {e}")),
            Err(_) => Err(format!("{name}: timed out after {ms} ms")),
        }
    })
    .map_err(fail)
}

fn tcp_connect(_: &mut Ctx, args: Vec<Value>) -> Result {
    let host = text(&args[0]).to_string();
    let port = int(&args[1]);
    let Ok(port) = u16::try_from(port) else {
        return Err(fail(format!("tcp_connect: bad port {port}")));
    };
    let shown = format!("{host}:{port}");
    let stream = bridge::wait(async move {
        tokio::time::timeout(
            Duration::from_secs(30),
            TcpStream::connect((host.as_str(), port)),
        )
        .await
    })
    .map_err(|_| fail(format!("cannot connect to {shown}: timed out")))?
    .map_err(|e| fail(format!("cannot connect to {shown}: {e}")))?;
    Ok(socket_value(stream))
}

fn tcp_listen(_: &mut Ctx, args: Vec<Value>) -> Result {
    let address = listen_address(text(&args[0]));
    let shown = address.clone();
    let listener = bridge::wait(async move { TcpListener::bind(&address).await })
        .map_err(|e| fail(format!("tcp_listen: cannot listen on {shown}: {e}")))?;
    let conns: Chan<Value> = Chan::new(0);
    let (tx, rx) = mpsc::channel::<TcpStream>(16);
    let program = conns.clone();
    bridge::runtime().spawn(async move {
        loop {
            tokio::select! {
                accepted = listener.accept() => match accepted {
                    Ok((stream, _)) => {
                        if tx.send(stream).await.is_err() {
                            return; // the program closed the channel
                        }
                    }
                    Err(_) => tokio::time::sleep(Duration::from_millis(50)).await,
                },
                // Closing the channel stops the listener and frees the port.
                _ = bridge::closed(program.clone()) => return,
            }
        }
    });
    let source: Source<TcpStream> = Arc::new(Mutex::new(rx));
    bridge::pump(source, conns.clone(), socket_value);
    Ok(Value::Chan(conns))
}

/// If `bytes` ends inside a UTF-8 character, read the rest of it.
async fn finish_char(
    reader: &mut BufReader<OwnedReadHalf>,
    bytes: &mut Vec<u8>,
) -> std::io::Result<()> {
    for _ in 0..3 {
        match std::str::from_utf8(bytes) {
            Err(e) if e.error_len().is_none() => match reader.read_u8().await {
                Ok(b) => bytes.push(b),
                Err(_) => return Ok(()),
            },
            _ => return Ok(()),
        }
    }
    Ok(())
}

fn sock_read(_: &mut Ctx, args: Vec<Value>) -> Result {
    let s = socket(&args[0]);
    let max = int(&args[1]);
    if max <= 0 {
        return Err(fail(format!("sock_read needs a size above 0, not {max}")));
    }
    let max = (max as usize).min(64 * 1024);
    let task = Arc::clone(&s);
    let bytes = run(&s, "sock_read", Vec::new(), async move {
        let mut reader = task.reader.lock().await;
        let mut buf = vec![0u8; max];
        let n = reader.read(&mut buf).await?;
        buf.truncate(n);
        if n > 0 {
            finish_char(&mut reader, &mut buf).await?;
        }
        Ok(buf)
    })?;
    Ok(string(String::from_utf8_lossy(&bytes).as_ref()))
}

fn sock_readline(_: &mut Ctx, args: Vec<Value>) -> Result {
    let s = socket(&args[0]);
    let task = Arc::clone(&s);
    let line = run(&s, "sock_readline", Vec::new(), async move {
        let mut reader = task.reader.lock().await;
        let mut line = Vec::new();
        (&mut *reader)
            .take(64 << 20)
            .read_until(b'\n', &mut line)
            .await?;
        Ok(line)
    })?;
    Ok(if line.is_empty() {
        Value::Nil
    } else {
        string(String::from_utf8_lossy(&line).as_ref())
    })
}

fn sock_write(_: &mut Ctx, args: Vec<Value>) -> Result {
    let s = socket(&args[0]);
    let data = text(&args[1]).to_string();
    let len = data.len() as i64;
    let task = Arc::clone(&s);
    let open = run(&s, "sock_write", false, async move {
        let mut writer = task.writer.lock().await;
        writer.write_all(data.as_bytes()).await?;
        writer.flush().await?;
        Ok(true)
    })?;
    if !open {
        return Err(fail("sock_write: the socket is closed"));
    }
    Ok(Value::Int(len))
}

fn sock_timeout(_: &mut Ctx, args: Vec<Value>) -> Result {
    let ms = int(&args[1]);
    if ms < 0 {
        return Err(fail(format!(
            "sock_timeout needs 0 or more milliseconds, not {ms}"
        )));
    }
    socket(&args[0])
        .timeout_ms
        .store(ms as u64, Ordering::Relaxed);
    Ok(Value::Bool(false))
}

fn sock_close(_: &mut Ctx, args: Vec<Value>) -> Result {
    let s = socket(&args[0]);
    let _ = s.closed.send(true);
    // Send the other side the end of the stream; a socket that is already
    // gone needs nothing.
    bridge::wait(async move {
        let mut writer = s.writer.lock().await;
        let _ = writer.shutdown().await;
    });
    Ok(Value::Bool(false))
}

pub fn add(lib: &mut Library) {
    lib.handle("Socket")
        .func("tcp_connect(host string, port int) Socket", tcp_connect)
        .func("tcp_listen(address string) chan Socket", tcp_listen)
        .func("sock_read(s Socket, max int) string", sock_read)
        .func("sock_readline(s Socket) string?", sock_readline)
        .func("sock_write(s Socket, data string) int", sock_write)
        .func("sock_timeout(s Socket, ms int)", sock_timeout)
        .func("sock_close(s Socket)", sock_close);
}
