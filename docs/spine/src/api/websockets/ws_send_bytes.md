# ws_send_bytes

**ws_send_bytes** — Send a binary message

## Description

```c
func ws_send_bytes(ws WebSocket, bytes list int) bool
```

## Parameters

- `ws`: The socket.
- `bytes`: The message, as a `list int` of values from 0 to 255.

## Return values

`true`, or `false` if the socket is closed.

## Errors

None: this function does not throw.

## See also

- [ws_send](ws_send.md)

---

Part of [WebSockets](../websockets.md).
