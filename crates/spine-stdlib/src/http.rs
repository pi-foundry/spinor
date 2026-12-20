//! HTTP: a server with routes, static files and WebSocket upgrades, and a
//! client. The protocol work is done by established crates (hyper and
//! axum for the server, reqwest for the client, rustls for TLS); this file
//! maps them to Spine values and to spins.
//!
//! A server hands each request to the program as an `HttpRequest` on a
//! channel. The program answers with `respond(req, resp)`, from any spin
//! and in any order. Requests that match no route, static files, body
//! limits and timeouts are handled by the server without the program.

use std::collections::{BTreeMap, HashMap};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::extract::ws::WebSocketUpgrade;
use axum::extract::{FromRequestParts, RawPathParams};
use axum::http::{HeaderMap, HeaderName, HeaderValue, Request, Response, StatusCode, header};
use axum::routing::{MethodFilter, MethodRouter, any, on};
use hyper::body::Incoming;
use hyper_util::rt::{TokioIo, TokioTimer};
use hyper_util::service::TowerToHyperService;
use spine::native::{Ctx, Library, NativeError};
use spine::value::{Handle, Key, StructInfo, Value};
use spinor::Chan;
use tokio::net::TcpListener;
use tokio::sync::{mpsc, oneshot, watch};
use tower::ServiceExt;
use tower_http::services::ServeDir;

use crate::bridge::{self, Source};
use crate::json;
use crate::ws::{self, WsShared};

type Result = std::result::Result<Value, NativeError>;

pub(crate) const PRELUDE: &str = r#"
// An HTTP response: what the program sends with `respond`, and what
// `http_get` and the other client calls return.
struct HttpResponse {
    int status;
    dict string string headers;
    string body;
    list string cookies;     // Set-Cookie values; use set_cookie
    list int bytes;          // a binary body (0 to 255 each), sent instead of body
}

// A request a server received. Header and cookie names are as sent, but
// header names are lowercase. `route` is the pattern that matched, such as
// "/users/{id}", and `params` holds its parts.
struct HttpRequest {
    int id;                  // which request: respond() uses it
    string method;
    string path;
    string route;
    dict string string params;
    dict string string query;
    dict string string headers;
    dict string string cookies;
    dict string string form; // a urlencoded form body, decoded
    string body;
    string remote;           // the client's address
    bool websocket;          // asks to become a WebSocket: see ws_accept
}
"#;

pub(crate) fn fail(msg: impl Into<String>) -> NativeError {
    NativeError::new("http", msg)
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn text(v: &Value) -> &str {
    match v {
        Value::Str(s) => s,
        other => unreachable!("expected a string, got a {}", other.type_name()),
    }
}

pub(crate) fn int(v: &Value) -> i64 {
    match v {
        Value::Int(n) => *n,
        other => unreachable!("expected an int, got a {}", other.type_name()),
    }
}

pub(crate) fn string(s: impl Into<Arc<str>>) -> Value {
    Value::Str(s.into())
}

fn struct_info(ctx: &Ctx, name: &str) -> Arc<StructInfo> {
    match ctx.new_struct(name, Vec::new()) {
        Value::Struct(info, _) => info,
        _ => unreachable!("new_struct makes a struct"),
    }
}

pub(crate) fn dict(pairs: impl IntoIterator<Item = (String, String)>) -> Value {
    let map: BTreeMap<Key, Value> = pairs
        .into_iter()
        .map(|(k, v)| (Key(string(k)), string(v)))
        .collect();
    Value::Dict(Arc::new(map))
}

pub(crate) fn dict_pairs(v: &Value) -> Vec<(String, String)> {
    match v {
        Value::Dict(d) => d
            .iter()
            .map(|(k, v)| (k.0.to_string(), v.to_string()))
            .collect(),
        _ => Vec::new(),
    }
}

pub(crate) fn byte_list(bytes: &[u8]) -> Value {
    Value::List(Arc::new(
        bytes.iter().map(|b| Value::Int(*b as i64)).collect(),
    ))
}

/// The bytes of a `list int`, each 0 to 255.
pub(crate) fn list_bytes(v: &Value, name: &str) -> std::result::Result<Vec<u8>, String> {
    let Value::List(items) = v else {
        unreachable!("expected a list int")
    };
    items
        .iter()
        .map(|item| match item {
            Value::Int(n) if (0..=255).contains(n) => Ok(*n as u8),
            other => Err(format!("{name}: a byte must be 0 to 255, not {other}")),
        })
        .collect()
}

// Pending requests: the program answers a request by its id.

/// How a request waits for the program.
pub(crate) enum Pending {
    Http(oneshot::Sender<Response<Body>>),
    WebSocket(oneshot::Sender<ws::Decision>),
}

fn pending() -> &'static Mutex<HashMap<i64, Pending>> {
    static PENDING: OnceLock<Mutex<HashMap<i64, Pending>>> = OnceLock::new();
    PENDING.get_or_init(Default::default)
}

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// Take the waiting side of request `id`, or `None` if it was answered or
/// gave up.
pub(crate) fn take_pending(id: i64) -> Option<Pending> {
    lock(pending()).remove(&id)
}

// Server configuration.

#[derive(Clone)]
struct RouteSpec {
    method: String,
    pattern: String,
}

#[derive(Clone)]
struct Config {
    address: String,
    routes: Vec<RouteSpec>,
    statics: Vec<(String, PathBuf)>,
    max_body: usize,
    timeout: Duration,
    tls: Option<(PathBuf, PathBuf)>,
}

/// What an `HttpServer` handle holds.
struct Server {
    config: Mutex<Config>,
    running: Mutex<Option<Running>>,
}

struct Running {
    address: SocketAddr,
    stop: watch::Sender<bool>,
    task: Option<tokio::task::JoinHandle<()>>,
}

fn server(v: &Value) -> Arc<Handle> {
    match v {
        Value::Handle(h) => Arc::new(h.clone()),
        other => unreachable!("expected an HttpServer, got a {}", other.type_name()),
    }
}

fn server_ref(h: &Handle) -> &Server {
    h.get::<Server>()
        .expect("an HttpServer handle holds a Server")
}

fn http_server(_: &mut Ctx, args: Vec<Value>) -> Result {
    let address = listen_address(text(&args[0]));
    Ok(Value::Handle(Handle::new(
        "HttpServer",
        Server {
            config: Mutex::new(Config {
                address,
                routes: Vec::new(),
                statics: Vec::new(),
                max_body: 1 << 20,
                timeout: Duration::from_secs(30),
                tls: None,
            }),
            running: Mutex::new(None),
        },
    )))
}

/// `":8080"` means every interface, as in Go.
pub(crate) fn listen_address(address: &str) -> String {
    if address.starts_with(':') {
        format!("0.0.0.0{address}")
    } else {
        address.to_string()
    }
}

fn configure(
    args: &[Value],
    name: &str,
    f: impl FnOnce(&mut Config) -> std::result::Result<(), String>,
) -> Result {
    let h = server(&args[0]);
    let srv = server_ref(&h);
    if lock(&srv.running).is_some() {
        return Err(fail(format!("{name}: the server has already started")));
    }
    f(&mut lock(&srv.config)).map_err(|e| fail(format!("{name}: {e}")))?;
    Ok(Value::Bool(false))
}

const METHODS: &[&str] = &[
    "GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS", "*", "WS",
];

fn http_route(_: &mut Ctx, args: Vec<Value>) -> Result {
    let method = text(&args[1]).to_ascii_uppercase();
    let pattern = text(&args[2]).to_string();
    configure(&args, "http_route", |c| {
        if !METHODS.contains(&method.as_str()) {
            return Err(format!(
                "unknown method {method:?}; use one of {}",
                METHODS.join(", ")
            ));
        }
        if !pattern.starts_with('/') {
            return Err(format!("the path {pattern:?} must start with /"));
        }
        if c.routes.iter().any(|r| {
            r.pattern == pattern && (r.method == method || r.method == "*" || method == "*")
        }) {
            return Err(format!("{method} {pattern} is already a route"));
        }
        c.routes.push(RouteSpec { method, pattern });
        Ok(())
    })
}

fn http_static(_: &mut Ctx, args: Vec<Value>) -> Result {
    let prefix = text(&args[1]).trim_end_matches('/').to_string();
    let dir = PathBuf::from(text(&args[2]));
    configure(&args, "http_static", |c| {
        if !prefix.is_empty() && !prefix.starts_with('/') {
            return Err(format!("the prefix {prefix:?} must start with /"));
        }
        if !dir.is_dir() {
            return Err(format!("{} is not a folder", dir.display()));
        }
        c.statics.push((prefix, dir));
        Ok(())
    })
}

fn http_limits(_: &mut Ctx, args: Vec<Value>) -> Result {
    let (max_body, timeout_ms) = (int(&args[1]), int(&args[2]));
    configure(&args, "http_limits", |c| {
        if max_body <= 0 || timeout_ms <= 0 {
            return Err("the body limit and the timeout must be above 0".into());
        }
        c.max_body = max_body as usize;
        c.timeout = Duration::from_millis(timeout_ms as u64);
        Ok(())
    })
}

fn http_tls(_: &mut Ctx, args: Vec<Value>) -> Result {
    let (cert, key) = (PathBuf::from(text(&args[1])), PathBuf::from(text(&args[2])));
    configure(&args, "http_tls", |c| {
        crate::tls::server_config(&cert, &key)?; // fail now, not at start
        c.tls = Some((cert, key));
        Ok(())
    })
}

// Building requests for the program.

/// What the request handlers share.
struct App {
    request_info: Arc<StructInfo>,
    requests: mpsc::Sender<Value>,
    max_body: usize,
    timeout: Duration,
    stop: watch::Receiver<bool>,
}

/// The client's address, put on each request by the connection loop.
#[derive(Clone, Copy)]
struct Remote(SocketAddr);

fn query_pairs(q: Option<&str>) -> Vec<(String, String)> {
    form_urlencoded::parse(q.unwrap_or("").as_bytes())
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect()
}

fn cookie_pairs(headers: &HeaderMap) -> Vec<(String, String)> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| cookie::Cookie::split_parse_encoded(v.to_string()))
        .filter_map(|c| c.ok())
        .map(|c| (c.name().to_string(), c.value().to_string()))
        .collect()
}

fn header_pairs(headers: &HeaderMap) -> Vec<(String, String)> {
    let mut map: BTreeMap<String, String> = BTreeMap::new();
    for (name, value) in headers {
        let value = String::from_utf8_lossy(value.as_bytes()).to_string();
        map.entry(name.as_str().to_string())
            .and_modify(|old| {
                old.push_str(", ");
                old.push_str(&value);
            })
            .or_insert(value);
    }
    map.into_iter().collect()
}

fn plain(status: StatusCode, msg: &str) -> Response<Body> {
    let mut resp = Response::new(Body::from(msg.to_string()));
    *resp.status_mut() = status;
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=utf-8"),
    );
    resp
}

/// Serve one request that matched `route`: hand it to the program and
/// wait for `respond`, or for `ws_accept` on a WebSocket route.
async fn handle(
    app: Arc<App>,
    route: Arc<str>,
    websocket: bool,
    req: Request<Body>,
) -> Response<Body> {
    let (mut parts, body) = req.into_parts();
    let upgrade = if websocket {
        match WebSocketUpgrade::from_request_parts(&mut parts, &()).await {
            Ok(u) => Some(u),
            Err(rejection) => return axum::response::IntoResponse::into_response(rejection),
        }
    } else {
        None
    };
    let params = match RawPathParams::from_request_parts(&mut parts, &()).await {
        Ok(p) => p
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
        Err(_) => Vec::new(),
    };
    let body = match axum::body::to_bytes(body, app.max_body).await {
        Ok(b) => b,
        Err(_) => {
            return plain(
                StatusCode::PAYLOAD_TOO_LARGE,
                &format!("the body is over the limit of {} bytes", app.max_body),
            );
        }
    };
    let is_form = parts
        .headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with("application/x-www-form-urlencoded"));
    let form = if is_form {
        form_urlencoded::parse(&body)
            .map(|(k, v)| (k.into_owned(), v.into_owned()))
            .collect()
    } else {
        Vec::new()
    };
    let remote = parts
        .extensions
        .get::<Remote>()
        .map(|r| r.0.to_string())
        .unwrap_or_default();
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed) as i64;
    let request = Value::Struct(
        Arc::clone(&app.request_info),
        vec![
            Value::Int(id),
            string(parts.method.as_str()),
            string(parts.uri.path()),
            string(&*route),
            dict(params),
            dict(query_pairs(parts.uri.query())),
            dict(header_pairs(&parts.headers)),
            dict(cookie_pairs(&parts.headers)),
            dict(form),
            string(String::from_utf8_lossy(&body).as_ref()),
            string(remote),
            Value::Bool(upgrade.is_some()),
        ],
    );

    let answer = if let Some(upgrade) = upgrade {
        let (tx, rx) = oneshot::channel();
        lock(pending()).insert(id, Pending::WebSocket(tx));
        if app.requests.send(request).await.is_err() {
            take_pending(id);
            return plain(StatusCode::SERVICE_UNAVAILABLE, "the server is stopping");
        }
        match tokio::time::timeout(app.timeout, rx).await {
            Ok(Ok(ws::Decision::Accept(shared))) => {
                let stop = app.stop.clone();
                let limit = app.max_body;
                return upgrade
                    .max_message_size(limit)
                    .max_frame_size(limit)
                    .on_failed_upgrade(|_| ())
                    .on_upgrade(move |socket| ws::serve_server_socket(socket, shared, stop));
            }
            Ok(Ok(ws::Decision::Reject(resp))) => Some(resp),
            _ => None,
        }
    } else {
        let (tx, rx) = oneshot::channel();
        lock(pending()).insert(id, Pending::Http(tx));
        if app.requests.send(request).await.is_err() {
            take_pending(id);
            return plain(StatusCode::SERVICE_UNAVAILABLE, "the server is stopping");
        }
        tokio::time::timeout(app.timeout, rx)
            .await
            .ok()
            .and_then(|r| r.ok())
    };
    match answer {
        Some(resp) => resp,
        None => {
            take_pending(id);
            plain(
                StatusCode::SERVICE_UNAVAILABLE,
                "the program did not answer in time",
            )
        }
    }
}

fn method_filter(method: &str) -> Option<MethodFilter> {
    Some(match method {
        "GET" | "WS" => MethodFilter::GET,
        "POST" => MethodFilter::POST,
        "PUT" => MethodFilter::PUT,
        "PATCH" => MethodFilter::PATCH,
        "DELETE" => MethodFilter::DELETE,
        "HEAD" => MethodFilter::HEAD,
        "OPTIONS" => MethodFilter::OPTIONS,
        _ => return None,
    })
}

fn build_router(config: &Config, app: Arc<App>) -> std::result::Result<Router, String> {
    let handler = |route: &str, websocket: bool| {
        let (app, route): (Arc<App>, Arc<str>) = (Arc::clone(&app), route.into());
        move |req: Request<Body>| handle(Arc::clone(&app), Arc::clone(&route), websocket, req)
    };
    // One method router per pattern, so GET and POST on one path work.
    let mut by_pattern: Vec<(String, MethodRouter)> = Vec::new();
    for r in &config.routes {
        let h = handler(&r.pattern, r.method == "WS");
        let add = |mr: Option<MethodRouter>| -> MethodRouter {
            match (mr, method_filter(&r.method)) {
                (None, Some(f)) => on(f, h),
                (Some(mr), Some(f)) => mr.on(f, h),
                (None, None) => any(h),
                (Some(mr), None) => mr.fallback(h),
            }
        };
        match by_pattern.iter_mut().find(|(p, _)| *p == r.pattern) {
            Some((_, mr)) => {
                let old = std::mem::take(mr);
                *mr = add(Some(old));
            }
            None => by_pattern.push((r.pattern.clone(), add(None))),
        }
    }
    // axum panics on a bad or overlapping pattern; report it instead.
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut router = Router::new();
        for (pattern, mr) in by_pattern {
            router = router.route(&pattern, mr);
        }
        for (prefix, dir) in &config.statics {
            let files = ServeDir::new(dir).append_index_html_on_directories(true);
            router = if prefix.is_empty() {
                router.fallback_service(files)
            } else {
                router.nest_service(prefix, files)
            };
        }
        if config.routes.is_empty() && config.statics.is_empty() {
            // `http_listen`: every request goes to the program.
            router = router.fallback(handler("", false));
        } else if !config.statics.iter().any(|(prefix, _)| prefix.is_empty()) {
            router = router.fallback(|req: Request<Body>| async move {
                plain(
                    StatusCode::NOT_FOUND,
                    &format!("no page at {}", req.uri().path()),
                )
            });
        }
        router.method_not_allowed_fallback(|req: Request<Body>| async move {
            plain(
                StatusCode::METHOD_NOT_ALLOWED,
                &format!("{} is not allowed on {}", req.method(), req.uri().path()),
            )
        })
    }))
    .map_err(|payload| {
        payload
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| payload.downcast_ref::<&str>().map(|s| s.to_string()))
            .unwrap_or_else(|| "bad routes".into())
    })
}

/// Accept connections until `stop` says so, then let each finish its
/// current request (within `grace`) and return.
async fn serve(
    listener: TcpListener,
    router: Router,
    tls: Option<tokio_rustls::TlsAcceptor>,
    mut stop: watch::Receiver<bool>,
    program_closed: Chan<Value>,
    stop_tx: watch::Sender<bool>,
) {
    let mut connections = tokio::task::JoinSet::new();
    loop {
        tokio::select! {
            accepted = listener.accept() => {
                let Ok((stream, addr)) = accepted else {
                    // Out of file descriptors and the like: wait a little.
                    tokio::time::sleep(Duration::from_millis(50)).await;
                    continue;
                };
                let service = router.clone().map_request(move |mut req: Request<Incoming>| {
                    req.extensions_mut().insert(Remote(addr));
                    req
                });
                let tls = tls.clone();
                let mut stop = stop.clone();
                connections.spawn(async move {
                    let service = TowerToHyperService::new(service);
                    let mut builder = hyper::server::conn::http1::Builder::new();
                    builder.timer(TokioTimer::new()).header_read_timeout(Duration::from_secs(30));
                    match tls {
                        Some(acceptor) => {
                            let Ok(Ok(stream)) = tokio::time::timeout(
                                Duration::from_secs(30),
                                acceptor.accept(stream),
                            ).await else {
                                return;
                            };
                            let conn = builder.serve_connection(TokioIo::new(stream), service).with_upgrades();
                            drive(conn, &mut stop).await;
                        }
                        None => {
                            let conn = builder.serve_connection(TokioIo::new(stream), service).with_upgrades();
                            drive(conn, &mut stop).await;
                        }
                    }
                });
            }
            _ = stop.changed() => break,
            _ = bridge::closed(program_closed.clone()) => {
                let _ = stop_tx.send(true);
                break;
            }
            // Forget connections that have finished.
            Some(_) = connections.join_next(), if !connections.is_empty() => {}
        }
    }
    drop(listener);
    while connections.join_next().await.is_some() {}
}

/// Serve one connection; on stop, finish the request in progress and
/// close it.
async fn drive<C>(conn: C, stop: &mut watch::Receiver<bool>)
where
    C: std::future::Future<Output = hyper::Result<()>> + GracefulShutdown,
{
    let mut conn = std::pin::pin!(conn);
    tokio::select! {
        _ = conn.as_mut() => return,
        _ = stop.wait_for(|s| *s) => {}
    }
    conn.as_mut().graceful_shutdown();
    let _ = conn.await;
}

/// hyper's connections that can stop between requests.
trait GracefulShutdown {
    fn graceful_shutdown(self: std::pin::Pin<&mut Self>);
}

impl<I, S> GracefulShutdown for hyper::server::conn::http1::UpgradeableConnection<I, S>
where
    I: hyper::rt::Read + hyper::rt::Write + Unpin + Send + 'static,
    S: hyper::service::HttpService<Incoming>,
    S::ResBody: hyper::body::Body + 'static,
    <S::ResBody as hyper::body::Body>::Error: Into<Box<dyn std::error::Error + Send + Sync>>,
{
    fn graceful_shutdown(self: std::pin::Pin<&mut Self>) {
        hyper::server::conn::http1::UpgradeableConnection::graceful_shutdown(self)
    }
}

fn start(ctx: &Ctx, h: &Handle) -> Result {
    let srv = server_ref(h);
    let mut running = lock(&srv.running);
    if running.is_some() {
        return Err(fail("http_start: the server has already started"));
    }
    let config = lock(&srv.config).clone();
    let tls = match &config.tls {
        Some((cert, key)) => Some(tokio_rustls::TlsAcceptor::from(Arc::new(
            crate::tls::server_config(cert, key).map_err(|e| fail(format!("http_start: {e}")))?,
        ))),
        None => None,
    };
    let address = config.address.clone();
    let listener = bridge::wait(async move { TcpListener::bind(&address).await })
        .map_err(|e| fail(format!("cannot listen on {}: {e}", config.address)))?;
    let bound = listener
        .local_addr()
        .map_err(|e| fail(format!("cannot listen on {}: {e}", config.address)))?;

    let (tx, rx) = mpsc::channel::<Value>(64);
    let (stop_tx, stop_rx) = watch::channel(false);
    let app = Arc::new(App {
        request_info: struct_info(ctx, "HttpRequest"),
        requests: tx,
        max_body: config.max_body,
        timeout: config.timeout,
        stop: stop_rx.clone(),
    });
    let router = build_router(&config, app).map_err(|e| fail(format!("http_start: {e}")))?;
    let requests: Chan<Value> = Chan::new(0);
    let task = bridge::runtime().spawn(serve(
        listener,
        router,
        tls,
        stop_rx,
        requests.clone(),
        stop_tx.clone(),
    ));
    *running = Some(Running {
        address: bound,
        stop: stop_tx,
        task: Some(task),
    });
    let source: Source<Value> = Arc::new(tokio::sync::Mutex::new(rx));
    bridge::pump(source, requests.clone(), |v| v);
    Ok(Value::Chan(requests))
}

fn http_start(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    let h = server(&args[0]);
    start(ctx, &h)
}

fn http_listen(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    let Value::Handle(h) = http_server(ctx, args)? else {
        unreachable!()
    };
    start(ctx, &h)
}

fn http_stop(_: &mut Ctx, args: Vec<Value>) -> Result {
    let h = server(&args[0]);
    let grace = Duration::from_millis(int(&args[1]).max(0) as u64);
    let task = {
        let mut running = lock(&server_ref(&h).running);
        let Some(r) = running.as_mut() else {
            return Err(fail("http_stop: the server has not started"));
        };
        let _ = r.stop.send(true);
        r.task.take()
    };
    if let Some(task) = task {
        // Wait for requests in progress, up to the grace period.
        let _ = bridge::wait_timeout(grace, async move {
            let _ = task.await;
        });
    }
    Ok(Value::Bool(false))
}

fn http_address(_: &mut Ctx, args: Vec<Value>) -> Result {
    let h = server(&args[0]);
    let running = lock(&server_ref(&h).running);
    match running.as_ref() {
        Some(r) => Ok(string(r.address.to_string())),
        None => Err(fail("http_address: the server has not started")),
    }
}

// Answering.

/// An `HttpResponse` value as a response to send.
pub(crate) fn to_response(v: &Value) -> std::result::Result<Response<Body>, String> {
    let Value::Struct(_, fields) = v else {
        unreachable!("expected an HttpResponse")
    };
    let status = int(&fields[0]);
    let status = u16::try_from(status)
        .ok()
        .and_then(|s| StatusCode::from_u16(s).ok())
        .ok_or_else(|| format!("{status} is not an HTTP status"))?;
    let bytes = list_bytes(&fields[4], "the response")?;
    let body = if bytes.is_empty() {
        Body::from(text(&fields[2]).to_string())
    } else {
        Body::from(bytes)
    };
    let mut resp = Response::new(body);
    *resp.status_mut() = status;
    let headers = resp.headers_mut();
    for (name, value) in dict_pairs(&fields[1]) {
        let name = HeaderName::from_bytes(name.as_bytes())
            .map_err(|_| format!("{name:?} is not a header name"))?;
        let value = HeaderValue::from_str(&value)
            .map_err(|_| format!("the {name} header has a character a header cannot hold"))?;
        headers.append(name, value);
    }
    if let Value::List(cookies) = &fields[3] {
        for c in cookies.iter() {
            let value = HeaderValue::from_str(&c.to_string())
                .map_err(|_| "a cookie has a character a header cannot hold".to_string())?;
            headers.append(header::SET_COOKIE, value);
        }
    }
    if !headers.contains_key(header::CONTENT_TYPE) {
        let default = if matches!(&fields[4], Value::List(b) if !b.is_empty()) {
            "application/octet-stream"
        } else {
            "text/plain; charset=utf-8"
        };
        headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(default));
    }
    Ok(resp)
}

fn request_id(v: &Value) -> i64 {
    match v {
        Value::Struct(_, fields) => int(&fields[0]),
        _ => unreachable!("expected an HttpRequest"),
    }
}

fn respond(_: &mut Ctx, args: Vec<Value>) -> Result {
    let resp = to_response(&args[1]).map_err(|e| fail(format!("respond: {e}")))?;
    Ok(Value::Bool(match take_pending(request_id(&args[0])) {
        Some(Pending::Http(tx)) => tx.send(resp).is_ok(),
        Some(Pending::WebSocket(tx)) => tx.send(ws::Decision::Reject(resp)).is_ok(),
        // Answered already, or the client gave up or timed out.
        None => false,
    }))
}

/// Accept a WebSocket request, for `ws_accept`.
pub(crate) fn accept_websocket(
    req: &Value,
    shared: Arc<WsShared>,
) -> std::result::Result<(), String> {
    match take_pending(request_id(req)) {
        Some(Pending::WebSocket(tx)) => tx
            .send(ws::Decision::Accept(shared))
            .map_err(|_| "the client has gone".to_string()),
        Some(other) => {
            lock(pending()).insert(request_id(req), other);
            Err("this request is not a WebSocket request (route it with \"WS\")".into())
        }
        None => Err("this request was answered already, or has timed out".into()),
    }
}

// Response builders.

fn response(ctx: &Ctx, status: i64, headers: Vec<(String, String)>, body: &str) -> Value {
    ctx.new_struct(
        "HttpResponse",
        vec![
            Value::Int(status),
            dict(headers),
            string(body),
            Value::List(Arc::default()),
            Value::List(Arc::default()),
        ],
    )
}

fn ctype(v: &str) -> Vec<(String, String)> {
    vec![("Content-Type".to_string(), v.to_string())]
}

fn resp_text(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    Ok(response(
        ctx,
        int(&args[0]),
        ctype("text/plain; charset=utf-8"),
        text(&args[1]),
    ))
}

fn resp_html(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    Ok(response(
        ctx,
        int(&args[0]),
        ctype("text/html; charset=utf-8"),
        text(&args[1]),
    ))
}

fn resp_json(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    let body = json::to_json(&args[1])
        .map_err(|e| NativeError::new("json", format!("resp_json: {e}")))?
        .to_string();
    Ok(response(
        ctx,
        int(&args[0]),
        ctype("application/json"),
        &body,
    ))
}

fn resp_bytes(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    list_bytes(&args[2], "resp_bytes").map_err(fail)?;
    let mut v = response(ctx, int(&args[0]), ctype(text(&args[1])), "");
    if let Value::Struct(_, fields) = &mut v {
        fields[4] = args[2].clone();
    }
    Ok(v)
}

fn resp_redirect(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    let headers = vec![("Location".to_string(), text(&args[0]).to_string())];
    Ok(response(ctx, 303, headers, ""))
}

fn set_cookie(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    let mut resp = args[0].clone();
    let (name, value, options) = (text(&args[1]), text(&args[2]), text(&args[3]));
    let line = if options.trim().is_empty() {
        format!("{name}={value}")
    } else {
        format!("{name}={value}; {}", options.trim())
    };
    let result = cookie::Cookie::parse(line.clone())
        .map_err(|e| fail(format!("set_cookie: {line:?} is not a cookie: {e}")))
        .map(|c| {
            if let Value::Struct(_, fields) = &mut resp
                && let Value::List(cookies) = &mut fields[3]
            {
                Arc::make_mut(cookies).push(string(c.to_string()));
            }
        });
    ctx.store(0, resp);
    result.map(|_| Value::Bool(false))
}

// The client.

fn client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        bridge::runtime(); // installs the TLS provider first
        reqwest::Client::builder()
            .user_agent("spine")
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .expect("spine: cannot set up the HTTP client")
    })
}

/// The response's parts: status, headers, body bytes.
type Answer = (u16, Vec<(String, String)>, Vec<u8>);

async fn fetch(
    method: reqwest::Method,
    url: String,
    headers: Vec<(String, String)>,
    body: Option<String>,
    timeout: Duration,
) -> std::result::Result<Answer, String> {
    let mut request = client().request(method, &url).timeout(timeout);
    for (name, value) in headers {
        request = request.header(name, value);
    }
    if let Some(body) = body {
        request = request.body(body);
    }
    let response = request.send().await.map_err(|e| describe(&url, &e))?;
    let status = response.status().as_u16();
    let headers = header_pairs(response.headers());
    let body = response.bytes().await.map_err(|e| describe(&url, &e))?;
    Ok((status, headers, body.to_vec()))
}

/// A client error with its causes, as one line.
fn describe(url: &str, e: &reqwest::Error) -> String {
    let what = if e.is_timeout() {
        "timed out".to_string()
    } else if e.is_builder() {
        "is not a URL this client can use".to_string()
    } else if e.is_connect() {
        "cannot connect".to_string()
    } else {
        "failed".to_string()
    };
    let mut causes = Vec::new();
    let mut source = std::error::Error::source(e);
    while let Some(s) = source {
        causes.push(s.to_string());
        source = s.source();
    }
    causes.dedup();
    if causes.is_empty() {
        format!("{url}: {what}")
    } else {
        format!("{url}: {what}: {}", causes.join(": "))
    }
}

fn client_response(ctx: &Ctx, answer: Answer) -> Value {
    let (status, headers, body) = answer;
    let (text, bytes) = match String::from_utf8(body) {
        Ok(text) => (text, Value::List(Arc::default())),
        Err(e) => {
            let bytes = e.into_bytes();
            (
                String::from_utf8_lossy(&bytes).to_string(),
                byte_list(&bytes),
            )
        }
    };
    ctx.new_struct(
        "HttpResponse",
        vec![
            Value::Int(status as i64),
            dict(headers),
            string(text),
            Value::List(Arc::default()),
            bytes,
        ],
    )
}

fn call(
    ctx: &Ctx,
    method: &str,
    url: &str,
    headers: Vec<(String, String)>,
    body: Option<String>,
    timeout_ms: i64,
) -> Result {
    let method = reqwest::Method::from_bytes(method.to_ascii_uppercase().as_bytes())
        .map_err(|_| fail(format!("{method:?} is not an HTTP method")))?;
    let timeout = Duration::from_millis(if timeout_ms > 0 {
        timeout_ms as u64
    } else {
        30_000
    });
    let url = url.to_string();
    let answer = bridge::wait(fetch(method, url, headers, body, timeout)).map_err(fail)?;
    Ok(client_response(ctx, answer))
}

fn http_get(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    call(ctx, "GET", text(&args[0]), Vec::new(), None, 0)
}

fn http_post(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    let headers = vec![("Content-Type".to_string(), text(&args[1]).to_string())];
    call(
        ctx,
        "POST",
        text(&args[0]),
        headers,
        Some(text(&args[2]).to_string()),
        0,
    )
}

fn http_request(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    let body = text(&args[3]);
    let body = (!body.is_empty()).then(|| body.to_string());
    call(
        ctx,
        text(&args[0]),
        text(&args[1]),
        dict_pairs(&args[2]),
        body,
        int(&args[4]),
    )
}

// URL encoding, as PHP's urlencode and urldecode.

fn urlencode(_: &mut Ctx, args: Vec<Value>) -> Result {
    let encoded: String = form_urlencoded::byte_serialize(text(&args[0]).as_bytes()).collect();
    // PHP keeps only letters, digits and -_. as they are; form_urlencoded
    // also keeps `*`.
    Ok(string(encoded.replace('*', "%2A")))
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
    Ok(string(String::from_utf8_lossy(&out).as_ref()))
}

pub fn add(lib: &mut Library) {
    lib.handle("HttpServer")
        .prelude(PRELUDE)
        .func("http_server(address string) HttpServer", http_server)
        .func("http_route(s HttpServer, method string, path string)", http_route)
        .func("http_static(s HttpServer, prefix string, folder string)", http_static)
        .func("http_limits(s HttpServer, max_body int, timeout_ms int)", http_limits)
        .func("http_tls(s HttpServer, cert_file string, key_file string)", http_tls)
        .func("http_start(s HttpServer) chan HttpRequest", http_start)
        .func("http_listen(address string) chan HttpRequest", http_listen)
        .func("http_address(s HttpServer) string", http_address)
        .func("http_stop(s HttpServer, grace_ms int)", http_stop)
        .func("respond(req HttpRequest, resp HttpResponse) bool", respond)
        .func("resp_text(status int, body string) HttpResponse", resp_text)
        .func("resp_html(status int, body string) HttpResponse", resp_html)
        .func("resp_json(status int, x T) HttpResponse", resp_json)
        .func(
            "resp_bytes(status int, content_type string, bytes list int) HttpResponse",
            resp_bytes,
        )
        .func("resp_redirect(url string) HttpResponse", resp_redirect)
        .func(
            "set_cookie(r &HttpResponse, name string, value string, options string)",
            set_cookie,
        )
        .func("http_get(url string) HttpResponse", http_get)
        .func(
            "http_post(url string, content_type string, body string) HttpResponse",
            http_post,
        )
        .func(
            "http_request(method string, url string, headers dict string string, body string, timeout_ms int) HttpResponse",
            http_request,
        )
        .func("urlencode(s string) string", urlencode)
        .func("urldecode(s string) string", urldecode);
}
