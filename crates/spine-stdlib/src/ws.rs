//! WebSockets, on axum (server side) and tokio-tungstenite (client side).
//!
//! Each socket has two bounded queues of 64 messages:
//!
//! - **Incoming.** The socket task reads frames and puts messages in the
//!   queue; `ws_messages` hands them to the program on a channel. When the
//!   program falls behind, the task stops reading, so the client slows
//!   down (TCP pushes back) instead of filling memory.
//! - **Outgoing.** `ws_send` puts a message in the queue and returns at
//!   once. A client that has 64 messages waiting is too slow: the socket is
//!   closed and `ws_send` returns `false`, so one slow client cannot hold
//!   up a broadcast to the others.
//!
//! Messages larger than the server's body limit (`http_limits`, 1 MiB by
//! default) close the connection. When a socket closes, for any reason,
//! the `ws_messages` channel is closed and later sends return `false`.

use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::extract::ws::{Message as AxMessage, WebSocket as AxSocket};
use axum::http::Response;
use futures_util::{SinkExt, StreamExt};
use spine::native::{Ctx, Library, NativeError};
use spine::value::{Handle, Value};
use spinor::Chan;
use tokio::sync::{mpsc, watch};
use tokio_tungstenite::tungstenite::Message as TgMessage;

use crate::bridge::{self, Source};
use crate::http::{self, byte_list, list_bytes, string, text};

type Result = std::result::Result<Value, NativeError>;

/// Messages each queue holds before the policies above apply.
const QUEUE: usize = 64;

pub(crate) const PRELUDE: &str = r#"
// A message received on a WebSocket: text, or bytes when `binary`.
struct WsMessage {
    string text;
    list int bytes;
    bool binary;
}
"#;

fn fail(msg: impl Into<String>) -> NativeError {
    NativeError::new("websocket", msg)
}

/// The program's answer to a WebSocket request.
pub(crate) enum Decision {
    Accept(Arc<WsShared>),
    Reject(Response<Body>),
}

enum Out {
    Text(String),
    Binary(Vec<u8>),
    Close,
}

enum In {
    Text(String),
    Binary(Vec<u8>),
}

/// What a `WebSocket` handle holds.
pub(crate) struct WsShared {
    id: i64,
    out: mpsc::Sender<Out>,
    incoming: Source<In>,
    closed: AtomicBool,
    kill: watch::Sender<bool>,
    /// The socket task's ends of the queues, taken when it starts.
    ends: Mutex<Option<(mpsc::Receiver<Out>, mpsc::Sender<In>)>>,
}

impl WsShared {
    fn new() -> Arc<WsShared> {
        static NEXT: AtomicI64 = AtomicI64::new(1);
        let (out_tx, out_rx) = mpsc::channel(QUEUE);
        let (in_tx, in_rx) = mpsc::channel(QUEUE);
        let (kill, _) = watch::channel(false);
        Arc::new(WsShared {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            out: out_tx,
            incoming: Arc::new(tokio::sync::Mutex::new(in_rx)),
            closed: AtomicBool::new(false),
            kill,
            ends: Mutex::new(Some((out_rx, in_tx))),
        })
    }

    fn take_ends(&self) -> Option<(mpsc::Receiver<Out>, mpsc::Sender<In>)> {
        self.ends.lock().unwrap_or_else(|e| e.into_inner()).take()
    }

    fn shut(&self) {
        self.closed.store(true, Ordering::SeqCst);
        let _ = self.kill.send(true);
    }

    /// Queue `msg`; a full queue means a slow client, which is cut off.
    fn send(&self, msg: Out) -> bool {
        if self.closed.load(Ordering::SeqCst) {
            return false;
        }
        match self.out.try_send(msg) {
            Ok(()) => true,
            Err(mpsc::error::TrySendError::Full(_)) => {
                self.shut();
                false
            }
            Err(mpsc::error::TrySendError::Closed(_)) => {
                self.closed.store(true, Ordering::SeqCst);
                false
            }
        }
    }
}

/// Run an accepted server-side socket until either side closes it, the
/// program cuts it off, or the server stops.
pub(crate) async fn serve_server_socket(
    socket: AxSocket,
    shared: Arc<WsShared>,
    mut stop: watch::Receiver<bool>,
) {
    let Some((mut out_rx, in_tx)) = shared.take_ends() else {
        return;
    };
    let mut kill = shared.kill.subscribe();
    let (mut sink, mut stream) = socket.split();
    let writer = async {
        loop {
            let msg = tokio::select! {
                m = out_rx.recv() => m,
                _ = kill.wait_for(|k| *k) => None,
                _ = stop.wait_for(|s| *s) => None,
            };
            let frame = match msg {
                Some(Out::Text(t)) => AxMessage::Text(t.into()),
                Some(Out::Binary(b)) => AxMessage::Binary(b.into()),
                Some(Out::Close) | None => {
                    let _ = sink.send(AxMessage::Close(None)).await;
                    return;
                }
            };
            if sink.send(frame).await.is_err() {
                return;
            }
        }
    };
    let reader = async {
        while let Some(Ok(msg)) = stream.next().await {
            let item = match msg {
                AxMessage::Text(t) => In::Text(t.to_string()),
                AxMessage::Binary(b) => In::Binary(b.to_vec()),
                AxMessage::Close(_) => return,
                AxMessage::Ping(_) | AxMessage::Pong(_) => continue,
            };
            if in_tx.send(item).await.is_err() {
                return;
            }
        }
    };
    tokio::select! {
        _ = writer => {}
        _ = reader => {}
    }
    shared.closed.store(true, Ordering::SeqCst);
}

/// The same for a client socket from `ws_connect`.
async fn serve_client_socket<S>(
    socket: tokio_tungstenite::WebSocketStream<S>,
    shared: Arc<WsShared>,
) where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
{
    let Some((mut out_rx, in_tx)) = shared.take_ends() else {
        return;
    };
    let mut kill = shared.kill.subscribe();
    let (mut sink, mut stream) = socket.split();
    let writer = async {
        loop {
            let msg = tokio::select! {
                m = out_rx.recv() => m,
                _ = kill.wait_for(|k| *k) => None,
            };
            let frame = match msg {
                Some(Out::Text(t)) => TgMessage::Text(t.into()),
                Some(Out::Binary(b)) => TgMessage::Binary(b.into()),
                Some(Out::Close) | None => {
                    let _ = sink.send(TgMessage::Close(None)).await;
                    return;
                }
            };
            if sink.send(frame).await.is_err() {
                return;
            }
        }
    };
    let reader = async {
        while let Some(Ok(msg)) = stream.next().await {
            let item = match msg {
                TgMessage::Text(t) => In::Text(t.to_string()),
                TgMessage::Binary(b) => In::Binary(b.to_vec()),
                TgMessage::Close(_) => return,
                _ => continue,
            };
            if in_tx.send(item).await.is_err() {
                return;
            }
        }
    };
    tokio::select! {
        _ = writer => {}
        _ = reader => {}
    }
    shared.closed.store(true, Ordering::SeqCst);
}

fn handle_value(shared: Arc<WsShared>) -> Value {
    Value::Handle(Handle::new("WebSocket", shared))
}

fn shared(v: &Value) -> Arc<WsShared> {
    match v {
        Value::Handle(h) => Arc::clone(
            h.get::<Arc<WsShared>>()
                .expect("a WebSocket handle holds a WsShared"),
        ),
        other => unreachable!("expected a WebSocket, got a {}", other.type_name()),
    }
}

fn ws_accept(_: &mut Ctx, args: Vec<Value>) -> Result {
    let s = WsShared::new();
    http::accept_websocket(&args[0], Arc::clone(&s))
        .map_err(|e| fail(format!("ws_accept: {e}")))?;
    Ok(handle_value(s))
}

fn ws_connect(_: &mut Ctx, args: Vec<Value>) -> Result {
    let url = text(&args[0]).to_string();
    let s = WsShared::new();
    let task_shared = Arc::clone(&s);
    let shown = url.clone();
    bridge::wait(async move {
        let (socket, _) = tokio::time::timeout(
            std::time::Duration::from_secs(30),
            tokio_tungstenite::connect_async(url.as_str()),
        )
        .await
        .map_err(|_| "timed out".to_string())?
        .map_err(|e| e.to_string())?;
        tokio::spawn(serve_client_socket(socket, task_shared));
        Ok::<_, String>(())
    })
    .map_err(|e| fail(format!("ws_connect {shown}: {e}")))?;
    Ok(handle_value(s))
}

fn ws_send(_: &mut Ctx, args: Vec<Value>) -> Result {
    Ok(Value::Bool(
        shared(&args[0]).send(Out::Text(text(&args[1]).to_string())),
    ))
}

fn ws_send_bytes(_: &mut Ctx, args: Vec<Value>) -> Result {
    let bytes = list_bytes(&args[1], "ws_send_bytes").map_err(fail)?;
    Ok(Value::Bool(shared(&args[0]).send(Out::Binary(bytes))))
}

fn ws_close(_: &mut Ctx, args: Vec<Value>) -> Result {
    let s = shared(&args[0]);
    if !s.send(Out::Close) {
        s.shut();
    }
    s.closed.store(true, Ordering::SeqCst);
    Ok(Value::Bool(false))
}

fn ws_id(_: &mut Ctx, args: Vec<Value>) -> Result {
    Ok(Value::Int(shared(&args[0]).id))
}

fn ws_messages(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    let s = shared(&args[0]);
    let info = match ctx.new_struct("WsMessage", Vec::new()) {
        Value::Struct(info, _) => info,
        _ => unreachable!(),
    };
    let out: Chan<Value> = Chan::new(0);
    bridge::pump(Arc::clone(&s.incoming), out.clone(), move |m| {
        let fields = match m {
            In::Text(t) => vec![string(t), Value::List(Arc::default()), Value::Bool(false)],
            In::Binary(b) => vec![string(""), byte_list(&b), Value::Bool(true)],
        };
        Value::Struct(Arc::clone(&info), fields)
    });
    Ok(Value::Chan(out))
}

pub fn add(lib: &mut Library) {
    lib.handle("WebSocket")
        .prelude(PRELUDE)
        .func("ws_accept(req HttpRequest) WebSocket", ws_accept)
        .func("ws_connect(url string) WebSocket", ws_connect)
        .func("ws_messages(ws WebSocket) chan WsMessage", ws_messages)
        .func("ws_send(ws WebSocket, text string) bool", ws_send)
        .func(
            "ws_send_bytes(ws WebSocket, bytes list int) bool",
            ws_send_bytes,
        )
        .func("ws_close(ws WebSocket)", ws_close)
        .func("ws_id(ws WebSocket) int", ws_id);
}
