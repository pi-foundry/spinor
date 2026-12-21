# http_limits

**http_limits** — Limit body size and answer time

## Description

```c
func http_limits(s HttpServer, max_body int, timeout_ms int)
```

## Parameters

- `s`: The server, before `http_start`.
- `max_body`: The largest request body (and WebSocket message) in bytes; the default is 1 MiB.
- `timeout_ms`: How long the program has to answer before the client gets `503`; the default is 30 s.

## Return values

Nothing.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
func main() {
    HttpServer s = http_server("127.0.0.1:0");
    http_limits(s, 10, 30000);
    http_route(s, "POST", "/upload");
    chan HttpRequest requests = http_start(s);
    HttpResponse r = http_post("http://" + http_address(s) + "/upload", "text/plain", "far more than ten bytes");
    print(r.status);
    http_stop(s, 1000);
    return;
}
```

The above example will output:

```text
413
```

---

Part of [HTTP](../http.md).
