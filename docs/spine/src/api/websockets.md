# WebSockets

Two-way messages between a browser and the program. The server side is
axum's WebSocket upgrade; the client is
[tokio-tungstenite](https://crates.io/crates/tokio-tungstenite). A route
with the method `"WS"` brings WebSocket requests to the program, which
accepts them with `ws_accept`.

Each socket has two queues of 64 messages. When the program reads too
slowly, the socket stops reading, so the client slows down. When a client
reads too slowly and 64 messages wait for it, the socket is closed and
`ws_send` returns `false`, so one slow browser cannot hold up a broadcast.

## Types

### WebSocket

```c
WebSocket   // a handle: no fields, made only by the library
```

An open WebSocket. Copies refer to the same socket.

### WsMessage

```c
struct WsMessage {
    string text;
    list int bytes;
    bool binary;
}
```

One message: `text` for a text message, or `bytes` (values 0 to 255) with `binary` true for a binary one.

## Functions

| Function | Description |
| --- | --- |
| [ws_accept](websockets/ws_accept.md) | Accept a WebSocket request |
| [ws_connect](websockets/ws_connect.md) | Connect to a WebSocket server |
| [ws_messages](websockets/ws_messages.md) | The channel of arriving messages |
| [ws_send](websockets/ws_send.md) | Send a text message |
| [ws_send_bytes](websockets/ws_send_bytes.md) | Send a binary message |
| [ws_close](websockets/ws_close.md) | Close a WebSocket |
| [ws_id](websockets/ws_id.md) | A number for a WebSocket |
