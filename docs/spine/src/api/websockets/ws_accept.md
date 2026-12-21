# ws_accept

**ws_accept** — Accept a WebSocket request

## Description

```c
func ws_accept(req HttpRequest) WebSocket
```

Accepts a request that arrived on a `"WS"` route. To refuse one, answer it with `respond` instead.

## Parameters

- `req`: The request; its `websocket` field is true.

## Return values

The open `WebSocket`.

## Errors

Throws an `Error` with area `"websocket"` if the request is not a WebSocket request or was already answered.

## Examples

**Example #1: An echo server and its client**

```c
func echo(ws WebSocket) {
    for (WsMessage m in ws_messages(ws)) {
        ws_send(ws, "you said: " + m.text);
    }
    return;
}

func serve(requests chan HttpRequest) {
    for (HttpRequest r in requests) {
        spin echo(ws_accept(r));
    }
    return;
}

func main() {
    HttpServer s = http_server("127.0.0.1:0");
    http_route(s, "WS", "/echo");
    spin serve(http_start(s));

    WebSocket ws = ws_connect("ws://" + http_address(s) + "/echo");
    chan WsMessage inbox = ws_messages(ws);
    ws_send(ws, "hi");
    WsMessage m = <-inbox;
    print(m.text);
    ws_close(ws);
    http_stop(s, 1000);
    return;
}
```

The above example will output:

```text
you said: hi
```

---

Part of [WebSockets](../websockets.md).
