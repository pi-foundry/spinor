# tcp_listen

**tcp_listen** — Accept TCP connections

## Description

```c
func tcp_listen(address string) chan Socket
```

Listens on `address` and sends each new connection on the returned channel. Read it with a `for` loop, usually starting a spin per connection. Closing the channel stops the listener.

## Parameters

- `address`: `"127.0.0.1:7000"` for this machine only, or `":7000"` for every interface.

## Return values

A `chan Socket` of new connections.

## Errors

Throws an `Error` with area `"net"` if the address is taken or invalid.

## See also

- [tcp_connect](tcp_connect.md)
- [http_server](../http/http_server.md)

---

Part of [TCP](../tcp.md).
