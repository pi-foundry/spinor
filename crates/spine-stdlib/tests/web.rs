//! The web stack as Spine programs see it: routing, bad input, limits,
//! timeouts, graceful shutdown, static files, WebSockets, JSON, templates
//! and TLS. Clients are plain Rust threads where the test needs bytes the
//! Spine client would never send (a `..` path, a half request).

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use spine::native::Library;
use spine::{Options, RunError};

fn run_lib(
    src: &str,
    lib: &Library,
    workers: usize,
    args: Vec<String>,
) -> (String, Result<(), RunError>) {
    let program = spine::compile_with(src, lib).unwrap_or_else(|e| panic!("{e:?}"));
    let buf = Arc::new(Mutex::new(Vec::<u8>::new()));
    let out: spine::Output = buf.clone();
    let mut options = Options {
        workers,
        ..Options::default()
    };
    if !args.is_empty() {
        options.args = args;
    }
    let result = spine::interp::run_with(&program, lib, out, &options);
    let text = String::from_utf8(buf.lock().unwrap().clone()).unwrap();
    (text, result)
}

fn output(src: &str) -> String {
    let (text, result) = run_lib(src, &spine_stdlib::library(), 2, Vec::new());
    if let Err(e) = result {
        panic!("{e}\noutput so far:\n{text}");
    }
    text
}

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

/// Send raw bytes, read the whole answer (the server closes or the
/// client half-closes).
fn raw(port: u16, request: &str) -> String {
    for _ in 0..300 {
        if let Ok(mut s) = TcpStream::connect(("127.0.0.1", port)) {
            s.set_read_timeout(Some(Duration::from_secs(30))).unwrap();
            s.write_all(request.as_bytes()).unwrap();
            let mut answer = Vec::new();
            let _ = s.read_to_end(&mut answer);
            return String::from_utf8_lossy(&answer).into_owned();
        }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("nothing listens on port {port}");
}

fn get(port: u16, path: &str) -> String {
    raw(
        port,
        &format!("GET {path} HTTP/1.1\r\nHost: t\r\nConnection: close\r\n\r\n"),
    )
}

fn status(answer: &str) -> u16 {
    answer
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0)
}

fn body(answer: &str) -> &str {
    answer.split_once("\r\n\r\n").map_or("", |(_, b)| b)
}

/// A server program that answers until `/stop`, in a thread.
fn serve(port: u16, setup: &str, answer: &str) -> thread::JoinHandle<String> {
    let src = format!(
        r#"
func handle(r HttpRequest) {{
    {answer}
    return;
}}

func main() {{
    HttpServer s = http_server("127.0.0.1:{port}");
    http_route(s, "GET", "/stop");
    {setup}
    chan HttpRequest reqs = http_start(s);
    for (HttpRequest r in reqs) {{
        if (r.path == "/stop") {{
            respond(r, resp_text(200, "bye"));
            http_stop(s, 2000);
        }} else {{
            spin handle(r);
        }}
    }}
    print("stopped");
    return;
}}
"#
    );
    thread::spawn(move || output(&src))
}

#[test]
fn routes_params_methods_and_not_found() {
    let port = free_port();
    let server = serve(
        port,
        r#"http_route(s, "GET", "/users/{id}");
           http_route(s, "POST", "/users/{id}");
           http_route(s, "*", "/any");
           http_route(s, "GET", "/files/{*rest}");"#,
        r#"respond(r, resp_text(200, $"{r.method} {r.route} {r.params} {r.query} {r.cookies}"));"#,
    );
    let a = raw(
        port,
        "GET /users/42?sort=name&x=%C3%B1 HTTP/1.1\r\nHost: t\r\nCookie: a=1; b=two\r\nConnection: close\r\n\r\n",
    );
    assert_eq!(status(&a), 200, "{a}");
    assert_eq!(
        body(&a),
        r#"GET /users/{id} {"id": "42"} {"sort": "name", "x": "ñ"} {"a": "1", "b": "two"}"#
    );
    let b = raw(
        port,
        "POST /users/7 HTTP/1.1\r\nHost: t\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
    );
    assert!(
        body(&b).starts_with("POST /users/{id} {\"id\": \"7\"}"),
        "{b}"
    );
    assert!(body(&get(port, "/files/a/b/c.txt")).contains(r#"{"rest": "a/b/c.txt"}"#));
    let d = raw(
        port,
        "DELETE /any HTTP/1.1\r\nHost: t\r\nConnection: close\r\n\r\n",
    );
    assert!(body(&d).starts_with("DELETE /any"), "{d}");
    let e = raw(
        port,
        "DELETE /users/1 HTTP/1.1\r\nHost: t\r\nConnection: close\r\n\r\n",
    );
    assert_eq!(status(&e), 405, "{e}");
    assert_eq!(status(&get(port, "/nothing")), 404);
    get(port, "/stop");
    assert_eq!(server.join().unwrap(), "stopped\n");
}

#[test]
fn bad_requests_limits_and_timeouts() {
    let port = free_port();
    let server = serve(
        port,
        r#"http_route(s, "POST", "/echo");
           http_route(s, "GET", "/silent");
           http_limits(s, 100, 300);"#,
        r#"if (r.path == "/silent") {
               sleep(600);
               print("late answer accepted:", respond(r, resp_text(200, "too late")));
           } else {
               respond(r, resp_text(200, $"{strlen(r.body)} bytes, form {r.form}"));
           }"#,
    );
    let ok = raw(
        port,
        "POST /echo HTTP/1.1\r\nHost: t\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: 12\r\nConnection: close\r\n\r\na=1&b=x+y%21",
    );
    assert_eq!(
        body(&ok),
        r#"12 bytes, form {"a": "1", "b": "x y!"}"#,
        "{ok}"
    );
    let big = format!(
        "POST /echo HTTP/1.1\r\nHost: t\r\nContent-Length: 500\r\nConnection: close\r\n\r\n{}",
        "x".repeat(500)
    );
    assert_eq!(status(&raw(port, &big)), 413);
    assert_eq!(status(&raw(port, "GARBAGE\r\n\r\n")), 400);
    assert_eq!(
        status(&raw(port, "GET / HTTP/1.1\r\nBad Header\r\n\r\n")),
        400
    );
    let started = Instant::now();
    let slow = get(port, "/silent");
    assert_eq!(status(&slow), 503, "{slow}");
    assert!(
        started.elapsed() < Duration::from_millis(550),
        "{:?}",
        started.elapsed()
    );
    thread::sleep(Duration::from_millis(400)); // let the late answer happen
    get(port, "/stop");
    assert_eq!(
        server.join().unwrap(),
        "late answer accepted: false\nstopped\n"
    );
}

#[test]
fn graceful_stop_finishes_requests_in_progress() {
    let port = free_port();
    let server = serve(
        port,
        r#"http_route(s, "GET", "/slow");"#,
        r#"sleep(300); respond(r, resp_text(200, "finished"));"#,
    );
    let slow = thread::spawn(move || get(port, "/slow"));
    thread::sleep(Duration::from_millis(100));
    // Stop while /slow is still working.
    assert_eq!(body(&get(port, "/stop")), "bye");
    let answer = slow.join().unwrap();
    assert_eq!(body(&answer), "finished", "{answer}");
    assert_eq!(server.join().unwrap(), "stopped\n");
    // The port is free again.
    assert!(TcpStream::connect(("127.0.0.1", port)).is_err());
}

#[test]
fn many_requests_at_once() {
    // Every handler waits at a gate until all 64 requests have arrived. If the
    // server handled requests one after another, the first handler would wait
    // for ever and no answer would come. So 64 correct answers prove that all
    // 64 requests were in progress at once. (A time limit on the whole run
    // failed on slow CI machines.)
    let port = free_port();
    let src = format!(
        r#"
func handle(r HttpRequest, arrived chan int, release chan int) {{
    arrived <- 1;
    <-release;
    respond(r, resp_text(200, r.params["n"]));
    return;
}}

func gate(arrived chan int, release chan int, n int) {{
    for (int i = 0; i < n; i = i + 1) {{
        <-arrived;
    }}
    for (int j = 0; j < n; j = j + 1) {{
        release <- 1;
    }}
    return;
}}

func main() {{
    HttpServer s = http_server("127.0.0.1:{port}");
    http_route(s, "GET", "/stop");
    http_route(s, "GET", "/n/{{n}}");
    chan int arrived = chan(0);
    chan int release = chan(0);
    spin gate(arrived, release, 64);
    chan HttpRequest reqs = http_start(s);
    for (HttpRequest r in reqs) {{
        if (r.path == "/stop") {{
            respond(r, resp_text(200, "bye"));
            http_stop(s, 2000);
        }} else {{
            spin handle(r, arrived, release);
        }}
    }}
    print("stopped");
    return;
}}
"#
    );
    let server = thread::spawn(move || output(&src));
    let clients: Vec<_> = (0..64)
        .map(|n| thread::spawn(move || body(&get(port, &format!("/n/{n}"))).to_string()))
        .collect();
    for (n, c) in clients.into_iter().enumerate() {
        assert_eq!(c.join().unwrap(), n.to_string());
    }
    assert_eq!(body(&get(port, "/stop")), "bye");
    assert_eq!(server.join().unwrap(), "stopped\n");
}

#[test]
fn static_files_stay_in_their_folder() {
    let dir = std::env::temp_dir().join(format!("spine-static-{}", free_port()));
    std::fs::create_dir_all(dir.join("public/sub")).unwrap();
    std::fs::write(dir.join("public/hello.txt"), "hello file").unwrap();
    std::fs::write(dir.join("public/sub/page.html"), "<p>page</p>").unwrap();
    std::fs::write(dir.join("secret.txt"), "secret").unwrap();
    let port = free_port();
    let public = dir.join("public");
    let server = serve(
        port,
        &format!(r#"http_static(s, "/static", "{}");"#, public.display()),
        "respond(r, resp_text(200, \"program\"));",
    );
    let a = get(port, "/static/hello.txt");
    assert_eq!(body(&a), "hello file");
    assert!(
        a.to_ascii_lowercase().contains("content-type: text/plain"),
        "{a}"
    );
    let b = get(port, "/static/sub/page.html");
    assert!(
        b.to_ascii_lowercase().contains("content-type: text/html"),
        "{b}"
    );
    for path in [
        "/static/../secret.txt",
        "/static/%2e%2e/secret.txt",
        "/static/sub/../../secret.txt",
        "/static/..%2fsecret.txt",
        "/static/%2e%2e%2fsecret.txt",
    ] {
        let answer = get(port, path);
        assert!(!answer.contains("secret"), "{path} leaked:\n{answer}");
        assert_ne!(status(&answer), 200, "{path}");
    }
    get(port, "/stop");
    server.join().unwrap();
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn websockets_echo_close_and_cut_off_slow_clients() {
    let src = r#"
func echo(ws WebSocket) {
    for (WsMessage m in ws_messages(ws)) {
        if (m.binary) {
            ws_send_bytes(ws, reverse_bytes(m.bytes));
        } else {
            ws_send(ws, "echo: " + m.text);
        }
    }
    print("server side saw the close");
    return;
}

func reverse_bytes(b list int) list int {
    list int r = b;
    reverse(r);
    return r;
}

// Sends until the client is cut off for not reading.
func flood(ws WebSocket, done chan int) {
    string big = str_repeat("x", 65536);
    int sent = 0;
    while (ws_send(ws, big) && sent < 100000) {
        sent = sent + 1;
        yield;
    }
    done <- sent;
    return;
}

func main() {
    HttpServer s = http_server("127.0.0.1:0");
    http_route(s, "WS", "/echo");
    http_route(s, "WS", "/flood");
    http_route(s, "GET", "/plain");
    chan HttpRequest reqs = http_start(s);
    chan int done = chan(1);
    spin serve(reqs, done);
    string base = "ws://" + http_address(s);

    WebSocket c = ws_connect(base + "/echo");
    chan WsMessage inbox = ws_messages(c);
    print(ws_send(c, "hello"), (<-inbox).text);
    ws_send_bytes(c, [1, 2, 3, 255]);
    WsMessage m = <-inbox;
    print(m.binary, m.bytes);
    ws_close(c);
    print("send after close:", ws_send(c, "x"));
    bool got = recv(inbox, m);
    print("client channel closed:", !got);

    // A client that never reads: the server is told it is too slow.
    WebSocket slow = ws_connect(base + "/flood");
    int sent = <-done;
    print("slow client cut off:", sent < 100000);

    // A plain GET on a WebSocket route is refused.
    print("plain GET:", http_get("http://" + http_address(s) + "/echo").status);
    http_stop(s, 500);
    return;
}

func serve(reqs chan HttpRequest, done chan int) {
    for (HttpRequest r in reqs) {
        if (r.route == "/echo") {
            spin echo(ws_accept(r));
        } else if (r.route == "/flood") {
            spin flood(ws_accept(r), done);
        }
    }
    return;
}
"#;
    let out = output(src);
    // The server's spin prints when it sees the close, at a moment that
    // depends on timing; the other lines come in order.
    let lines: Vec<&str> = out
        .lines()
        .filter(|l| *l != "server side saw the close")
        .collect();
    assert_eq!(lines[0], "true echo: hello");
    assert_eq!(lines[1], "true [255, 3, 2, 1]");
    assert_eq!(lines[2], "send after close: false");
    assert_eq!(lines[3], "client channel closed: true");
    assert!(out.contains("server side saw the close\n"), "{out}");
    assert!(out.contains("slow client cut off: true\n"), "{out}");
    assert!(out.contains("plain GET: 400\n"), "{out}");
}

#[test]
fn json_round_trips_and_errors() {
    let out = output(
        r#"
struct Tag { string name; int? weight; }
struct Post {
    string title;
    list Tag tags;
    dict string float scores;
    (int, string) pair;
    bool draft;
    char grade;
    set int ids;
}

func main() {
    Post p = json_decode("{\"title\": \"Hi\", \"tags\": [{\"name\": \"a\", \"weight\": 2}, {\"name\": \"b\", \"weight\": null}], \"scores\": {\"x\": 1, \"y\": 2.5}, \"pair\": [7, \"seven\"], \"grade\": \"A\", \"ids\": [3, 1, 3], \"extra\": true}");
    print(json_encode(p));
    print(p.tags[1].weight == nil, p.draft, p.pair.1);
    list string bad = [
        "{\"title\": 5}",
        "{\"tags\": [{\"weight\": 1.5}]}",
        "{\"pair\": [1]}",
        "{\"grade\": \"AB\"}",
        "{\"scores\": {\"x\": \"high\"}}",
        "[1, 2",
        "{\"tags\": [{\"weight\": 99999999999999999999}]}"
    ];
    for (string s in bad) {
        try {
            Post q = json_decode(s);
            print("decoded?", q.title);
        } catch (Error e) {
            print(e.area, e.msg);
        }
    }
    dict int string d = {1: "one"};
    print(json_encode(d), json_encode(nil), json_encode([1.5, 2.0]), json_encode('x'));
    chan int c = chan(1);
    try { json_encode(c); } catch (Error e) { print(e.msg); }
    try { json_encode(0.0 / 0.0); } catch (Error e) { print(e.msg); }
    list int nums = json_decode("[1, 2, 3]");
    print(nums, json_valid("{"), json_valid("{}"));
    print(json_pretty({"a": [1, 2]}));
    return;
}
"#,
    );
    let want = r#"{"title":"Hi","tags":[{"name":"a","weight":2},{"name":"b","weight":null}],"scores":{"x":1.0,"y":2.5},"pair":[7,"seven"],"draft":false,"grade":"A","ids":[1,3]}
true false seven
json $.title: expected a string, found a whole number
json $.tags[0].weight: 1.5 is not a whole number, so it does not fit an int
json $.pair: expected an array of 2 items for (int, string), found 1
json $.grade: a char needs a string of one character
json $.scores.x: expected a float, found a string
json bad JSON: EOF while parsing a list at line 1 column 5
json $.tags[0].weight: 1e+20 is too large for an int
{"1":"one"} null [1.5,2.0] "x"
json_encode: a channel has no JSON form
json_encode: NaN has no JSON form
[1, 2, 3] false true
{
  "a": [
    1,
    2
  ]
}
"#;
    assert_eq!(out, want);
}

#[test]
fn json_decode_needs_a_known_type() {
    let errors = spine::compile_with(
        "func main() { print(json_decode(\"1\")); return; }",
        &spine_stdlib::library(),
    )
    .unwrap_err();
    assert!(
        errors[0]
            .to_string()
            .contains("needs to know the type it returns"),
        "{errors:?}"
    );
}

#[test]
fn templates_escape_inherit_and_stay_in_their_folder() {
    let dir = std::env::temp_dir().join(format!("spine-tpl-{}", free_port()));
    let t = dir.join("templates");
    std::fs::create_dir_all(t.join("parts")).unwrap();
    std::fs::write(
        t.join("base.html"),
        "<h1>{% block title %}{% endblock %}</h1>{% block body %}{% endblock %}",
    )
    .unwrap();
    std::fs::write(
        t.join("page.html"),
        "{% extends \"base.html\" %}{% block title %}{{ title }}{% endblock %}\
         {% block body %}{% for x in items %}{% include \"parts/item.html\" %}{% endfor %}{% endblock %}",
    )
    .unwrap();
    std::fs::write(t.join("parts/item.html"), "[{{ loop.index }}:{{ x }}]").unwrap();
    std::fs::write(t.join("note.txt"), "plain {{ x }}").unwrap();
    std::fs::write(t.join("broken.html"), "ok\n{% if %}").unwrap();
    std::fs::write(dir.join("secret.txt"), "secret").unwrap();
    std::os::unix::fs::symlink(dir.join("secret.txt"), t.join("link.html")).unwrap();
    let src = format!(
        r#"
struct Page {{ string title; list string items; }}
func main() {{
    template_dir("{}");
    print(render("page.html", Page{{title: "<A&B>", items: ["<b>", "it's"]}}));
    print(render("note.txt", {{"x": "<raw in text>"}}));
    print(render_string("{{{{ x }}}} {{{{ x|safe }}}} {{{{ x|upper }}}} {{{{ n|default(0) + 1 }}}}", {{"x": "<i>"}}));
    for (string name in ["broken.html", "../secret.txt", "link.html", "missing.html", "parts/../../secret.txt"]) {{
        try {{ print(render(name, {{"x": "1"}})); }} catch (Error e) {{ print(e.area, e.msg); }}
    }}
    return;
}}
"#,
        t.display()
    );
    let out = output(&src);
    let want = "<h1>&lt;A&amp;B&gt;</h1>[1:&lt;b&gt;][2:it&#x27;s]\n\
                plain <raw in text>\n\
                &lt;i&gt; <i> &lt;I&gt; 1\n\
                template broken.html, line 2: syntax error: unexpected end of block\n\
                template invalid operation: the template name \"../secret.txt\" is not allowed\n\
                template invalid operation: the template \"link.html\" is outside the template folder\n\
                template template not found: template \"missing.html\" does not exist\n\
                template invalid operation: the template name \"parts/../../secret.txt\" is not allowed\n";
    assert_eq!(out, want);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_panicking_rust_function_becomes_an_error() {
    let mut lib = spine_stdlib::library();
    lib.func("boom(n int) int", |_, args| {
        if let spine::value::Value::Int(0) = args[0] {
            panic!("division by zero in a binding");
        }
        Ok(spine::value::Value::Int(1))
    });
    let src = r#"
func main() {
    try {
        boom(0);
    } catch (Error e) {
        print(e.area, e.msg);
    }
    print(boom(1));
    return;
}
"#;
    let (out, result) = run_lib(src, &lib, 1, Vec::new());
    result.unwrap();
    assert_eq!(
        out,
        "native a Rust function failed (it panicked: division by zero in a binding)\n1\n"
    );
}

#[test]
fn tls_server_with_a_generated_certificate() {
    let dir = std::env::temp_dir().join(format!("spine-tls-{}", free_port()));
    std::fs::create_dir_all(&dir).unwrap();
    let cert = rcgen::generate_simple_self_signed(vec!["localhost".to_string()]).unwrap();
    std::fs::write(dir.join("cert.pem"), cert.cert.pem()).unwrap();
    std::fs::write(dir.join("key.pem"), cert.signing_key.serialize_pem()).unwrap();
    let port = free_port();
    let server = serve(
        port,
        &format!(
            r#"http_tls(s, "{0}/cert.pem", "{0}/key.pem"); http_route(s, "GET", "/hi");"#,
            dir.display()
        ),
        r#"respond(r, resp_text(200, "secret hello"));"#,
    );
    let rt = tokio::runtime::Runtime::new().unwrap();
    let pem = cert.cert.pem();
    let (hi, stop) = rt.block_on(async move {
        let client = reqwest::Client::builder()
            .add_root_certificate(reqwest::Certificate::from_pem(pem.as_bytes()).unwrap())
            .no_proxy()
            .build()
            .unwrap();
        let url = format!("https://localhost:{port}");
        let mut hi = None;
        for _ in 0..200 {
            if let Ok(r) = client.get(format!("{url}/hi")).send().await {
                hi = Some(r.text().await.unwrap());
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let stop = client
            .get(format!("{url}/stop"))
            .send()
            .await
            .unwrap()
            .text()
            .await
            .unwrap();
        (hi, stop)
    });
    assert_eq!(hi.as_deref(), Some("secret hello"));
    assert_eq!(stop, "bye");
    assert_eq!(server.join().unwrap(), "stopped\n");
    // Plain HTTP on the TLS port gets no page.
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_server_with_only_static_files_keeps_running() {
    // A server with no routes once closed its request channel by itself
    // within about 50 ms, which stopped it.
    let dir = std::env::temp_dir().join(format!("spine-static-only-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("hello.txt"), "static hello").unwrap();
    let src = format!(
        r#"
func main() {{
    HttpServer s = http_server("127.0.0.1:0");
    http_static(s, "/static", "{}");
    chan HttpRequest requests = http_start(s);
    sleep(300);
    HttpResponse r = http_get("http://" + http_address(s) + "/static/hello.txt");
    print(r.status, r.body);
    http_stop(s, 1000);
    return;
}}
"#,
        dir.display()
    );
    assert_eq!(output(&src), "200 static hello\n");
    let _ = std::fs::remove_dir_all(&dir);
}
