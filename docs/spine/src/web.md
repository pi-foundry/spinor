# Web applications

Spine can serve a small web application from one file: HTTP routes, HTML
pages from templates, JSON APIs, static files and WebSockets. The
protocols come from established Rust crates; Spine's part is to hand each
request to the program as a value on a channel, and to let spins wait on
the network without holding a worker thread.

```text
spine examples/web/guestbook/guestbook.spn       # then open http://127.0.0.1:8080/
spine examples/web/chat/chat.spn                 # a chat with rooms
spine examples/web/jobs/jobs.spn                 # background jobs with live progress
spine examples/web/echo/echo.spn --check         # each example also has a scripted test
```

## How it fits together

- **The runtime.** spinor schedules spins; it does not poll sockets.
  Network I/O runs on a small [tokio](https://tokio.rs) runtime in the
  same process: 2 threads by default (`SPINE_IO_THREADS=4` changes it),
  plus up to 16 threads for reading static files. A connection costs a
  tokio task, not a thread.
- **The bridge.** A spin that calls `http_get` or `sock_read` parks on a
  spinor channel; the tokio task sends the result there and the spin runs
  again. Meanwhile its worker thread runs other spins. While such a call
  is pending, spinor's deadlock check knows a wake-up is coming
  (`spinor::outside_work`), so a server waiting for its next request is
  not called stuck.
- **Back-pressure.** Values from the network to the program (requests,
  connections, WebSocket messages) pass through bounded queues. A program
  that falls behind slows the network side down; nothing queues without
  limit.

| Part | Crate |
| --- | --- |
| HTTP server, routing, WebSocket upgrade | [axum](https://crates.io/crates/axum) on [hyper](https://crates.io/crates/hyper) |
| Static files | [tower-http](https://crates.io/crates/tower-http) `ServeDir` |
| HTTP client | [reqwest](https://crates.io/crates/reqwest) |
| TLS | [rustls](https://crates.io/crates/rustls) with aws-lc-rs |
| WebSocket client | [tokio-tungstenite](https://crates.io/crates/tokio-tungstenite) |
| JSON | [serde_json](https://crates.io/crates/serde_json) |
| Templates | [MiniJinja](https://crates.io/crates/minijinja) |

All are MIT or Apache-2.0 licensed and actively maintained (checked
December 2026).

## An HTTP server

```c
func serve(requests chan HttpRequest) {
    for (HttpRequest r in requests) {
        if (r.route == "/hello/{name}") {
            respond(r, resp_text(200, "Hello, " + r.params["name"]));
        } else if (r.route == "/api/sum") {
            try {
                Numbers n = json_decode(r.body);
                respond(r, resp_json(200, {"total": sum(n.values)}));
            } catch (Error e) {
                respond(r, resp_json(400, {"error": e.msg}));
            }
        }
    }
    return;
}

func main() {
    HttpServer s = http_server(":8080");          // every interface, port 8080
    http_route(s, "GET", "/hello/{name}");
    http_route(s, "POST", "/api/sum");
    http_static(s, "/static", "public");          // files, served without the program
    http_limits(s, 1048576, 30000);               // 1 MiB bodies, 30 s to answer
    spin serve(http_start(s));
    ...
}
```

The server checks each request against the routes before the program sees
it: no route gives `404`, the wrong method `405` (with `Allow`), a body over
the limit `413`, and a malformed request `400`. Everything else arrives on
the channel. Several spins may read the channel, and answers may come in
any order, from any spin.

| Function | What it does |
| --- | --- |
| `http_server(address)` | A server to set up: `"127.0.0.1:8080"`, `":8080"` (every interface) or `"127.0.0.1:0"` (any free port). |
| `http_route(s, method, path)` | Send matching requests to the program. `method` is `GET`, `POST`, `PUT`, `PATCH`, `DELETE`, `HEAD`, `OPTIONS`, `"*"` for any, or `"WS"` for a WebSocket. Paths take parameters: `/users/{id}`, and `/files/{*rest}` for the rest of the path. |
| `http_static(s, prefix, folder)` | Serve the files of `folder` under `prefix`, with content types from their names. A path that would leave the folder (`..`, encoded or not) gets `404`. |
| `http_limits(s, max_body, timeout_ms)` | The largest body (and WebSocket message) in bytes, and how long the program has to answer before the client gets `503`. Defaults: 1 MiB and 30 s. |
| `http_tls(s, cert_file, key_file)` | Serve HTTPS with a certificate chain and a private key in PEM files. |
| `http_start(s)` | Start listening and return the `chan HttpRequest`. Throws if the address is taken. |
| `http_address(s)` | The address it listens on, with the real port: `"127.0.0.1:41733"`. |
| `http_stop(s, grace_ms)` | Stop: accept no more connections, let requests in progress finish (up to `grace_ms`), then close the channel. Closing the channel yourself does the same. |
| `respond(req, resp)` | Answer a request. `false` if it was answered already or timed out. |
| `http_listen(address)` | A server with no routes, started: every request goes to the program. |

### Requests and responses

```c
struct HttpRequest {
    int id;                  // which request: respond() uses it
    string method;           // "GET"
    string path;             // "/users/42"
    string route;            // "/users/{id}", the pattern that matched
    dict string string params;   // {"id": "42"}
    dict string string query;    // ?sort=name -> {"sort": "name"}
    dict string string headers;  // names in lowercase
    dict string string cookies;
    dict string string form;     // a urlencoded form body, decoded
    string body;
    string remote;           // "127.0.0.1:50412"
    bool websocket;          // asks to become a WebSocket
}

struct HttpResponse {
    int status;
    dict string string headers;
    string body;
    list string cookies;     // Set-Cookie values; set_cookie adds them
    list int bytes;          // a binary body (each 0 to 255), sent instead of body
}
```

| Function | Makes |
| --- | --- |
| `resp_text(status, text)` | `text/plain; charset=utf-8` |
| `resp_html(status, html)` | `text/html; charset=utf-8` |
| `resp_json(status, x)` | `application/json`, from any value with a JSON form |
| `resp_bytes(status, content_type, bytes)` | A binary body from a `list int` |
| `resp_redirect(url)` | `303 See Other` to `url`: after a form, the browser loads the page with a GET |
| `set_cookie(resp, name, value, options)` | Adds a cookie to `resp` in place: `set_cookie(r, "sid", id, "Path=/; HttpOnly; Max-Age=3600")` |

Text bodies are UTF-8: bytes that are not become `�` in `body`. A request
body that must stay binary is out of reach for now (a `bytes` field on
requests is a planned addition); responses and WebSocket messages can be
binary.

## An HTTP client

| Function | What it does |
| --- | --- |
| `http_get(url)` | `GET`, and return the `HttpResponse`. |
| `http_post(url, content_type, body)` | `POST` a body. |
| `http_request(method, url, headers, body, timeout_ms)` | Any method, with headers; `timeout_ms` of `0` means 30 s. |

`http://` and `https://` both work; certificates are checked against the
system's trusted roots, and `HTTPS_PROXY` and the like are honored.
Redirects are not followed: a `3xx` comes back as it is, with its
`location` header. Any status is a response, not an error; failures to
connect, time-outs and bad URLs throw an `Error` with area `"http"`.

```c
HttpResponse r = http_request("PUT", "http://127.0.0.1:8080/items/3",
                              {"Content-Type": "application/json"}, json_encode(item), 5000);
if (r.status != 200) {
    print("failed:", r.status, r.body);
}
```

## JSON

| Function | What it does |
| --- | --- |
| `json_encode(x)`, `json_pretty(x)` | The JSON text of any value with a JSON form, compact or indented. |
| `json_decode(s)` | Read JSON into the type the program asks for: `Person p = json_decode(s);`. |
| `json_valid(s)` | Whether `s` is JSON. |

| Spine | JSON |
| --- | --- |
| `int`, `float` | number |
| `string`, `char` | string (a `char` is a string of one character) |
| `bool` | `true`, `false` |
| `nil` | `null` (only an optional type, `T?`, takes `null`) |
| `list T`, `set T`, tuples | array (a tuple needs exactly its number of items) |
| `dict string T`, `dict int T` | object (keys become strings, and back) |
| structs | object, fields in declared order; missing fields get their zero value, extra ones are ignored |
| channels, handles | no JSON form: `json_encode` throws |

Numbers: an `int` takes only whole numbers between -2⁶³ and 2⁶³-1; a
`float` takes any number, and an integer beyond 2⁵³ loses digits as in
JavaScript. `NaN` and the infinities have no JSON form. Errors throw an
`Error` with area `"json"` that says where: `$.items[2].price: expected a
float, found a string`.

## Templates

Templates use [MiniJinja](https://docs.rs/minijinja), which follows
[Jinja2](https://jinja.palletsprojects.com/templates/): `{{ value }}`,
`{% if %}`, `{% for x in xs %}` (with `loop.index`), `{% include %}`,
`{% extends %}` with `{% block %}`, `{% macro %}`, and filters such as
`|upper`, `|lower`, `|title`, `|length`, `|default(x)`, `|join(", ")`,
`|round`, `|urlencode`, `|tojson` and `|safe`.

| Function | What it does |
| --- | --- |
| `template_dir(path)` | The one folder templates load from. |
| `render(name, data)` | Render a template from that folder. |
| `render_string(source, data)` | Render a template given as text. |

`data` is any value with a JSON form; a struct or dict gives the template
its names: `render("page.html", Page{title: "Hi", items: xs})`.

- **Escaping.** HTML escaping is on for files ending in `.html`, `.htm`,
  `.xml` or `.svg`, and for `render_string`: `<`, `>`, `&`, `"`, `'` and `/`
  become entities. `{{ x|safe }}` prints trusted HTML as it is.
- **What escaping does not cover.** It makes text safe inside an element
  and inside a quoted attribute. A value placed in a URL needs `|urlencode`,
  one inside `<script>` needs `|tojson`, and a value in a `href` that could
  be `javascript:...` needs checking by the program.
- **Containment.** A name with a `..` part, or a part starting with a dot,
  is refused, and so is a file that a symbolic link leads outside the
  folder. Templates cannot call Spine functions, read files of their own
  or run code: they see only the data they are given.
- **Errors** name the template and the line: `page.html, line 12:
  undefined value`. A missing name is an error, except in `{% if x %}` and
  with `|default`.

## WebSockets

```c
http_route(s, "WS", "/chat/{room}");
...
for (HttpRequest r in requests) {
    if (r.route == "/chat/{room}") {
        spin talk(ws_accept(r), r.params["room"]);   // or respond(r, ...) to refuse
    }
}

func talk(ws WebSocket, room string) {
    for (WsMessage m in ws_messages(ws)) {           // ends when the socket closes
        ws_send(ws, "you said: " + m.text);
    }
    return;
}
```

| Function | What it does |
| --- | --- |
| `ws_accept(req)` | Accept a request on a `"WS"` route; returns a `WebSocket`. |
| `ws_connect(url)` | Connect to a `ws://` server (a client, for tests and tools). |
| `ws_messages(ws)` | A `chan WsMessage` of what arrives; it closes when the socket does. |
| `ws_send(ws, text)`, `ws_send_bytes(ws, bytes)` | Queue a message; `false` if the socket is closed or was cut off. |
| `ws_close(ws)` | Close the socket. |
| `ws_id(ws)` | A number for the socket, unique in the run: a dict key for a list of members. |

`struct WsMessage { string text; list int bytes; bool binary; }`

**Queues and slow clients.** Each socket has two queues of 64 messages.
When the program reads `ws_messages` too slowly, the socket stops reading,
so the client slows down. When a client reads too slowly and 64 messages
wait for it, the socket is closed and `ws_send` returns `false`: one slow
browser cannot hold up a broadcast to the others, and the program can drop
it from its list. A message over the server's size limit (`http_limits`)
closes the connection. When the server stops, its WebSockets close.

## TCP

| Function | What it does |
| --- | --- |
| `tcp_connect(host, port)` | Connect, and return a `Socket`. |
| `tcp_listen(address)` | Listen, and return a `chan Socket` of new connections. Closing it stops the listener. |
| `sock_read(s, max)` | 1 to `max` bytes, as soon as some arrive; `""` at the end of the stream. A read never splits a UTF-8 character. |
| `sock_readline(s)` | One line with its newline, or `nil` at the end, like `fgets`. |
| `sock_write(s, data)` | Send all of `data`. |
| `sock_timeout(s, ms)` | A deadline for each later read and write; `0` for none. A call that takes longer throws "timed out". |
| `sock_close(s)` | Close; a read waiting in another spin sees the end of the stream. |

## Logging and time

| Function | What it does |
| --- | --- |
| `log_debug(msg, fields)`, `log_info`, `log_warn`, `log_error` | One JSON line: `{"time":"2026-12-20T22:41:07.512Z","level":"info","msg":"started","port":"8080"}`. |
| `log_level(level)` | Drop lines below `"debug"`, `"info"` (the default), `"warn"` or `"error"`. |
| `log_file(path, max_bytes, keep)` | Write to `path` instead of standard error, appending. Once the file passes `max_bytes`, it becomes `path.1` (the old `.1` becomes `.2`, and so on) and a new one starts; `keep` old files stay (at least 1). `max_bytes` 0 never rotates; `log_file("", 0, 0)` goes back to standard error. Rotation is the [file-rotate](https://crates.io/crates/file-rotate) crate's. |

Each line is written whole and flushed at once, so lines from different
spins never mix and a crash loses nothing already logged. For time,
`time_ms`, `rfc3339` and the time zone functions are in
[the standard library](stdlib.md#time-zones-and-rfc-3339).

## Deploying

Two ways are equally supported.

**Behind Caddy (or another proxy).** The program serves plain HTTP on the
local machine, and [Caddy](https://caddyserver.com) handles certificates
(it gets and renews them by itself), HTTP/2 and HTTP/3:

```text
# Caddyfile
chat.example.com {
    reverse_proxy 127.0.0.1:8080
}
```

```c
HttpServer s = http_server("127.0.0.1:8080");   // reachable only through Caddy
```

Caddy passes WebSocket upgrades through with no extra setting. The
client's address arrives in the `x-forwarded-for` header, since `remote`
is then Caddy's address.

**With TLS in Spine.** `http_tls(s, "fullchain.pem", "privkey.pem")` serves
HTTPS directly, from certificate files you obtain elsewhere (for example
with certbot). Spine does not get or renew certificates; restart the
program after a renewal. Browsers connect with `wss://` to WebSocket
routes on such a server (HTTPS is tested; `wss://` from a browser is not
yet).

## Limits

- HTTP/1.1 only on the server (HTTP/2 through a proxy such as Caddy).
  One request per connection is not assumed: keep-alive works.
- Request bodies are text; see above. No multipart uploads yet.
- Each call through the bridge costs a short tokio task and a spinor
  channel. A route that answers at once served about 9,000 requests a
  second over keep-alive connections, measured with a Python client on
  the 4-CPU machine described in the README (the client was likely the
  limit). A server written for tokio directly is faster.
- `ws_connect` speaks `ws://` only (no `wss://` client).
- A template is read from disk on first use and kept; when its file
  changes, the next `render` reads it again, so a running server shows
  edits without a restart.

## What is tested

The test suite (`cargo test`) checks these with real sockets on the local
machine: routes, parameters, `404` and `405`; malformed requests (`400`);
body limits (`413`) and answer timeouts (`503`, and `respond` returning
`false` afterwards); graceful shutdown with a request in progress; 64
requests at once; static files and five ways of trying to leave their
folder; WebSocket text, binary, close, and a client cut off for not
reading; JSON round trips and every error kind; template escaping,
inheritance, includes and containment (including a symbolic link); HTTPS
with a generated certificate; and every example's scripted `--check` run.
The browser pages of the chat and the job dashboard were not run in a
browser by the test suite: their JavaScript is small and uses only
`WebSocket`, `fetch` and `textContent`.
