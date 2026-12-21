# ws_id

**ws_id** — A number for a WebSocket

## Description

```c
func ws_id(ws WebSocket) int
```

Unique among the sockets of a run: a handy dict key for a list of chat members.

## Parameters

- `ws`: The socket.

## Return values

A number above 0.

## Errors

None: this function does not throw.

## See also

- [ws_send](ws_send.md)

---

Part of [WebSockets](../websockets.md).
