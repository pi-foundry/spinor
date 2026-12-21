# ws_close

**ws_close** — Close a WebSocket

## Description

```c
func ws_close(ws WebSocket)
```

After this, `ws_send` returns `false` and the `ws_messages` channel closes.

## Parameters

- `ws`: The socket.

## Return values

Nothing.

## Errors

None: this function does not throw.

## See also

- [ws_accept](ws_accept.md)

---

Part of [WebSockets](../websockets.md).
