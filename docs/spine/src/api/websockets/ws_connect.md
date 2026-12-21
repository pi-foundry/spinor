# ws_connect

**ws_connect** — Connect to a WebSocket server

## Description

```c
func ws_connect(url string) WebSocket
```

A client, for tests and tools. Only `ws://` is supported for now.

## Parameters

- `url`: A `ws://` URL.

## Return values

The open `WebSocket`.

## Errors

Throws an `Error` with area `"websocket"` if the connection fails.

## See also

- [ws_accept](ws_accept.md)
- [ws_messages](ws_messages.md)

---

Part of [WebSockets](../websockets.md).
