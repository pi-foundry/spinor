# http_stop

**http_stop** — Stop a server

## Description

```c
func http_stop(s HttpServer, grace_ms int)
```

Accepts no more connections, lets requests in progress finish for up to `grace_ms`, then closes the request channel, so a `for` loop over it ends. Closing the channel yourself does the same.

## Parameters

- `s`: The server.
- `grace_ms`: How long requests in progress may take to finish.

## Return values

Nothing.

## Errors

None: this function does not throw.

## See also

- [http_start](http_start.md)

---

Part of [HTTP](../http.md).
