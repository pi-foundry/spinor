# http_start

**http_start** — Start listening

## Description

```c
func http_start(s HttpServer) chan HttpRequest
```

## Parameters

- `s`: The set-up server.

## Return values

The `chan HttpRequest` the requests arrive on. Several spins may read it. Keep it in a variable: once nothing refers to it, the server stops, as if it were closed.

## Errors

Throws an `Error` with area `"http"` if the address is taken.

## See also

- [http_server](http_server.md)
- [http_stop](http_stop.md)
- [respond](respond.md)

---

Part of [HTTP](../http.md).
