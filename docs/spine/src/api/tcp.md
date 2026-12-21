# TCP

Plain TCP connections, on [tokio](https://tokio.rs). A spin that waits for
the network parks without holding its worker thread, so one program can
serve many connections with one spin each. Errors throw an `Error` with
area `"net"`. For HTTP and WebSockets, see [HTTP](http.md) and
[WebSockets](websockets.md).

## Types

### Socket

```c
Socket   // a handle: no fields, made only by the library
```

An open TCP connection. Copies refer to the same connection; only `tcp_connect` and `tcp_listen` make one.

## Functions

| Function | Description |
| --- | --- |
| [tcp_connect](tcp/tcp_connect.md) | Connect to a TCP server |
| [tcp_listen](tcp/tcp_listen.md) | Accept TCP connections |
| [sock_read](tcp/sock_read.md) | Read what has arrived |
| [sock_readline](tcp/sock_readline.md) | Read one line |
| [sock_write](tcp/sock_write.md) | Send text |
| [sock_timeout](tcp/sock_timeout.md) | Set a deadline for reads and writes |
| [sock_close](tcp/sock_close.md) | Close a connection |
