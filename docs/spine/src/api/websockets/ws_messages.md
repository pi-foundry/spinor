# ws_messages

**ws_messages** — The channel of arriving messages

## Description

```c
func ws_messages(ws WebSocket) chan WsMessage
```

Read it with a `for` loop, which ends when the socket closes. Call it once per socket and keep the channel.

## Parameters

- `ws`: The socket.

## Return values

A `chan WsMessage`.

## Errors

None: this function does not throw.

## See also

- [ws_send](ws_send.md)
- [ws_accept](ws_accept.md)

---

Part of [WebSockets](../websockets.md).
