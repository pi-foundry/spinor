//! Sockets and HTTP, on this machine only: each test finds a free port,
//! and the other side is either the same Spine program or a plain Rust
//! thread.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use spine::{Options, RunError};

fn run(src: &str, workers: usize) -> (String, Result<(), RunError>) {
    let lib = spine_stdlib::library();
    let program = spine::compile_with(src, &lib).unwrap_or_else(|e| panic!("{e:?}"));
    let buf = Arc::new(Mutex::new(Vec::<u8>::new()));
    let out: spine::Output = buf.clone();
    let options = Options {
        workers,
        ..Options::default()
    };
    let result = spine::interp::run_with(&program, &lib, out, &options);
    let text = String::from_utf8(buf.lock().unwrap().clone()).unwrap();
    (text, result)
}

fn output(src: &str, workers: usize) -> String {
    let (text, result) = run(src, workers);
    if let Err(e) = result {
        panic!("{e}\noutput so far:\n{text}");
    }
    text
}

/// A port nobody listens on right now.
fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

#[test]
fn tcp_echo_between_spins() {
    let port = free_port();
    let src = format!(
        r#"
func echo(s Socket) {{
    string? line = sock_readline(s);
    while (line != nil) {{
        sock_write(s, "> " + (string) line);
        line = sock_readline(s);
    }}
    sock_close(s);
    return;
}}

func main() {{
    chan Socket conns = tcp_listen("127.0.0.1:{port}");
    // Connect first: the arguments of `spin` are read before it starts,
    // so `<-conns` waits right here for a connection.
    Socket c = tcp_connect("127.0.0.1", {port});
    spin echo(<-conns);
    print(sock_write(c, "one\ntwo\n"));
    printf("%s", (string) sock_readline(c));
    printf("%s", (string) sock_readline(c));
    sock_close(c);
    close(conns);
    return;
}}
"#
    );
    for workers in [1, 4] {
        assert_eq!(output(&src, workers), "8\n> one\n> two\n");
    }
}

#[test]
fn sock_read_returns_what_arrived_and_empty_at_the_end() {
    let port = free_port();
    let listener = TcpListener::bind(("127.0.0.1", port)).unwrap();
    let server = thread::spawn(move || {
        let (mut s, _) = listener.accept().unwrap();
        // "é" is two bytes: send its first byte alone, to check that a
        // read never splits a character.
        s.write_all(b"caf\xC3").unwrap();
        s.flush().unwrap();
        thread::sleep(Duration::from_millis(50));
        s.write_all(b"\xA9!").unwrap();
    });
    let src = format!(
        r#"
func main() {{
    Socket s = tcp_connect("127.0.0.1", {port});
    string all = "";
    string part = sock_read(s, 100);
    while (part != "") {{
        all = all + part;
        part = sock_read(s, 100);
    }}
    print(all, strlen(all));
    print(sock_readline(s));
    return;
}}
"#
    );
    assert_eq!(output(&src, 1), "café! 5\nnil\n");
    server.join().unwrap();
}

#[test]
fn waiting_on_the_network_is_not_a_deadlock() {
    // The program's only spin waits for a connection that comes 100 ms
    // later from a plain thread.
    let port = free_port();
    let client = thread::spawn(move || {
        thread::sleep(Duration::from_millis(100));
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.write_all(b"late\n").unwrap();
    });
    let src = format!(
        r#"
func main() {{
    chan Socket conns = tcp_listen(":{port}");
    Socket s = <-conns;
    print(trim((string) sock_readline(s)));
    close(conns);
    return;
}}
"#
    );
    assert_eq!(output(&src, 1), "late\n");
    client.join().unwrap();
}

#[test]
fn a_real_deadlock_is_still_found_after_network_calls() {
    let port = free_port();
    let src = format!(
        r#"
func main() {{
    chan Socket conns = tcp_listen("127.0.0.1:{port}");
    Socket c = tcp_connect("127.0.0.1", {port});
    sock_close(c);
    close(conns);
    chan int never = chan(0);
    print(<-never);
    return;
}}
"#
    );
    let (_, result) = run(&src, 1);
    let err = result.unwrap_err().to_string();
    assert!(err.contains("deadlock"), "{err}");
}

#[test]
fn http_server_answers_a_plain_client() {
    let port = free_port();
    let src = format!(
        r#"
func main() {{
    chan HttpRequest reqs = http_listen("127.0.0.1:{port}");
    for (HttpRequest r in reqs) {{
        dict string string h = {{"X-Count": $"{{strlen(r.body)}}"}};
        if (r.path == "/last") {{
            close(reqs);
        }}
        if (r.path != "/quiet") {{   // /quiet gets no answer
            HttpResponse resp = resp_text(202, $"{{r.method}} {{r.path}} {{r.headers["x-test"]}} {{r.body}}");
            resp.headers["X-Count"] = h["X-Count"];
            respond(r, resp);
        }}
    }}
    print("done");
    return;
}}
"#
    );
    let program = thread::spawn(move || output(&src, 2));

    fn ask(port: u16, request: &str) -> String {
        for _ in 0..200 {
            if let Ok(mut s) = TcpStream::connect(("127.0.0.1", port)) {
                s.set_read_timeout(Some(Duration::from_secs(60))).unwrap();
                s.write_all(request.as_bytes()).unwrap();
                let mut answer = String::new();
                s.read_to_string(&mut answer).unwrap();
                return answer;
            }
            thread::sleep(Duration::from_millis(10));
        }
        panic!("the Spine server never listened");
    }

    let a = ask(
        port,
        "POST /form?x=1 HTTP/1.1\r\nHost: t\r\nX-Test: yes\r\nContent-Length: 5\r\nConnection: close\r\n\r\nhello",
    );
    assert!(a.starts_with("HTTP/1.1 202 Accepted\r\n"), "{a}");
    assert!(a.to_ascii_lowercase().contains("\r\nx-count: 5\r\n"), "{a}");
    assert!(a.contains("text/plain; charset=utf-8"), "{a}");
    assert!(a.ends_with("\r\n\r\nPOST /form yes hello"), "{a}");

    let c = ask(port, "nonsense\r\n\r\n");
    assert!(c.starts_with("HTTP/1.1 400 "), "{c}");

    let d = ask(
        port,
        "GET /last HTTP/1.1\r\nHost: t\r\nConnection: close\r\n\r\n",
    );
    assert!(d.starts_with("HTTP/1.1 202 "), "{d}");
    assert_eq!(program.join().unwrap(), "done\n");
}

#[test]
fn http_client_reads_lengths_chunks_and_the_end_of_stream() {
    let port = free_port();
    let listener = TcpListener::bind(("127.0.0.1", port)).unwrap();
    let server = thread::spawn(move || {
        let answers: [&[u8]; 3] = [
            b"HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 200 OK\r\nContent-Length: 3\r\nX-A: 1\r\nx-a: 2\r\n\r\nabcEXTRA",
            b"HTTP/1.1 404 Not Found\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nnot\r\n6\r\n found\r\n0\r\n\r\n",
            b"HTTP/1.0 200 OK\r\n\r\nto the end",
        ];
        let mut seen = Vec::new();
        for answer in answers {
            let (mut s, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(s.try_clone().unwrap());
            let mut head = String::new();
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if line == "\r\n" {
                    break;
                }
                head.push_str(&line);
            }
            if let Some(len) = head.lines().find_map(|l| {
                l.to_ascii_lowercase()
                    .strip_prefix("content-length: ")
                    .map(str::to_string)
            }) {
                let mut body = vec![0; len.trim().parse().unwrap()];
                reader.read_exact(&mut body).unwrap();
                head.push_str(&String::from_utf8(body).unwrap());
            }
            seen.push(head);
            s.write_all(answer).unwrap();
        }
        seen
    });
    let src = format!(
        r#"
func main() {{
    string base = "http://127.0.0.1:{port}";
    HttpResponse r = http_get(base + "/a?q=" + urlencode("x y"));
    print(r.status, r.body, r.headers["x-a"]);
    r = http_post(base + "/b", "text/plain", "data");
    print(r.status, r.body);
    r = http_get(base);
    print(r.status, r.body);
    return;
}}
"#
    );
    assert_eq!(
        output(&src, 1),
        "200 abc 1, 2\n404 not found\n200 to the end\n"
    );
    let seen = server.join().unwrap();
    assert!(
        seen[0].starts_with("GET /a?q=x+y HTTP/1.1\r\n"),
        "{}",
        seen[0]
    );
    let lower: Vec<String> = seen.iter().map(|s| s.to_ascii_lowercase()).collect();
    assert!(
        lower[0].contains(&format!("host: 127.0.0.1:{port}\r\n")),
        "{}",
        seen[0]
    );
    assert!(seen[1].starts_with("POST /b HTTP/1.1\r\n"));
    assert!(
        lower[1].contains("content-type: text/plain\r\n"),
        "{}",
        seen[1]
    );
    assert!(seen[1].ends_with("\r\ndata"), "{}", seen[1]);
    assert!(seen[2].starts_with("GET / HTTP/1.1\r\n"));
}

#[test]
fn network_errors_are_thrown() {
    let port = free_port();
    let src = format!(
        r#"
func main() {{
    try {{ http_get("ftp://example.com/"); }} catch (Error e) {{ print(e.area); }}
    try {{ tcp_connect("127.0.0.1", -1); }} catch (Error e) {{ print(e.area, e.msg); }}
    try {{ http_get("http://127.0.0.1:{port}/"); }} catch (Error e) {{ print(e.area, strstr(e.msg, "cannot connect") != nil); }}
    try {{ tcp_connect("127.0.0.1", {port}); }} catch (Error e) {{ print(e.area); }}
    chan Socket one = tcp_listen("127.0.0.1:{port}");
    try {{ tcp_listen("127.0.0.1:{port}"); }} catch (Error e) {{ print(e.area); }}
    close(one);
    try {{ tcp_listen("nonsense"); }} catch (Error e) {{ print(e.area); }}
    return;
}}
"#
    );
    assert_eq!(
        output(&src, 1),
        "http\nnet tcp_connect: bad port -1\nhttp true\nnet\nnet\nnet\n"
    );
}

#[test]
fn url_encoding_follows_php() {
    let src = r#"
func main() {
    print(urlencode("a b+c&d=e/f?g~h_i.j-k"));
    print(urlencode("ñandú"));
    print(urldecode("a+b%2Bc%26%C3%B1"));
    print(urldecode("100%"), urldecode("%zz"), urldecode("%4"));
    print(urldecode(urlencode("round trip: ¿qué tal? 100%")));
    return;
}
"#;
    assert_eq!(
        output(src, 1),
        "a+b%2Bc%26d%3De%2Ff%3Fg%7Eh_i.j-k\n\
         %C3%B1and%C3%BA\n\
         a b+c&ñ\n\
         100% %zz %4\n\
         round trip: ¿qué tal? 100%\n"
    );
}
