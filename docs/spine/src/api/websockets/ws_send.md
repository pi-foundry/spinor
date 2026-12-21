# ws_send

**ws_send** — Send a text message

## Description

```c
func ws_send(ws WebSocket, text string) bool
```

Queues the message and returns at once.

## Parameters

- `ws`: The socket.
- `text`: The message.

## Return values

`true`, or `false` if the socket is closed or was cut off for reading too slowly.

## Errors

None: this function does not throw.

## Examples

**Example #1: Dropping members that went away**

```c
func broadcast(members dict int WebSocket, text string) dict int WebSocket {
    dict int WebSocket still = {};
    for ((int, WebSocket) m in items(members)) {
        if (ws_send(m.1, text)) {
            still[m.0] = m.1;
        }
    }
    return still;
}

func main() {
    return;
}
```

---

Part of [WebSockets](../websockets.md).
