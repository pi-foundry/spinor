# HTTP

A web server and client. The server is [axum](https://crates.io/crates/axum)
on [hyper](https://crates.io/crates/hyper), and the client is
[reqwest](https://crates.io/crates/reqwest). The server hands each request
to the program as a value on a channel; the program answers with
`respond`, from any spin, in any order. The [Web applications](../web.md)
chapter explains how the pieces fit together and how to deploy.

The server checks each request against the routes before the program sees
it: no route gives `404`, the wrong method `405` (with `Allow`), a body
over the limit `413`, and a malformed request `400`.

## Types

### HttpServer

```c
HttpServer   // a handle: no fields, made only by the library
```

A server being set up or running. Make one with `http_server`, add routes, then `http_start` it.

### HttpRequest

```c
struct HttpRequest {
    int id;
    string method;
    string path;
    string route;
    dict string string params;
    dict string string query;
    dict string string headers;
    dict string string cookies;
    dict string string form;
    string body;
    string remote;
    bool websocket;
}
```

One request. `route` is the pattern that matched (`"/users/{id}"`) and
`params` holds its parts (`{"id": "42"}`). `query`, `cookies` and `form`
(a urlencoded form body) come decoded; header names are lowercase. `id`
is what `respond` uses to find the request; `websocket` is true when the
client asks to become a WebSocket.

### HttpResponse

```c
struct HttpResponse {
    int status;
    dict string string headers;
    string body;
    list string cookies;
    list int bytes;
}
```

An answer, or what the client got back. Make one with the `resp_`
functions or as a struct literal. `bytes` holds a binary body (each value
0 to 255), sent instead of `body` when it is not empty. `cookies` holds
`Set-Cookie` values, which `set_cookie` adds. In a response the client got,
header names are lowercase.

## Functions

| Function | Description |
| --- | --- |
| [http_server](http/http_server.md) | Make a web server to set up |
| [http_route](http/http_route.md) | Send matching requests to the program |
| [http_static](http/http_static.md) | Serve a folder of files |
| [http_limits](http/http_limits.md) | Limit body size and answer time |
| [http_tls](http/http_tls.md) | Serve HTTPS |
| [http_start](http/http_start.md) | Start listening |
| [http_address](http/http_address.md) | Where a server listens |
| [http_stop](http/http_stop.md) | Stop a server |
| [respond](http/respond.md) | Answer a request |
| [http_listen](http/http_listen.md) | Start a server that takes every request |
| [resp_text](http/resp_text.md) | A plain-text response |
| [resp_html](http/resp_html.md) | An HTML response |
| [resp_json](http/resp_json.md) | A JSON response |
| [resp_bytes](http/resp_bytes.md) | A binary response |
| [resp_redirect](http/resp_redirect.md) | Send the browser to another URL |
| [set_cookie](http/set_cookie.md) | Add a cookie to a response |
| [http_get](http/http_get.md) | Fetch a URL |
| [http_post](http/http_post.md) | Post a body to a URL |
| [http_request](http/http_request.md) | Send any HTTP request |
