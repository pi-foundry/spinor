# http_route

**http_route** — Send matching requests to the program

## Description

```c
func http_route(s HttpServer, method string, path string)
```

Paths may hold parameters: `/users/{id}` matches one part, and
`/files/{*rest}` matches the rest of the path. The request's `route`
field tells the program which pattern matched.

## Parameters

- `s`: The server, before `http_start`.
- `method`: `GET`, `POST`, `PUT`, `PATCH`, `DELETE`, `HEAD`, `OPTIONS`, `"*"` for any method, or `"WS"` for a WebSocket.
- `path`: The path pattern.

## Return values

Nothing.

## Errors

Throws an `Error` with area `"http"` for a bad method or pattern, or after `http_start`.

## Examples

**Example #1**

```c
func main() {
    HttpServer s = http_server("127.0.0.1:0");
    http_route(s, "GET", "/users/{id}");
    http_route(s, "*", "/files/{*rest}");
    http_route(s, "WS", "/chat/{room}");
    return;
}
```

---

Part of [HTTP](../http.md).
