# sock_write

**sock_write** — Send text

## Description

```c
func sock_write(s Socket, data string) int
```

Sends all of `data` before it returns.

## Parameters

- `s`: The socket.
- `data`: The text to send.

## Return values

The number of bytes sent.

## Errors

Throws an `Error` with area `"net"` if the connection fails or times out.

## See also

- [sock_read](sock_read.md)

---

Part of [TCP](../tcp.md).
