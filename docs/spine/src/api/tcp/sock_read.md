# sock_read

**sock_read** — Read what has arrived

## Description

```c
func sock_read(s Socket, max int) string
```

Waits until some bytes arrive, then returns them; it does not wait for `max` bytes. A read never splits a UTF-8 character.

## Parameters

- `s`: The socket.
- `max`: The most bytes to return.

## Return values

1 to `max` bytes as text, or `""` once the other side has closed the connection.

## Errors

Throws an `Error` with area `"net"` if the connection fails or a timeout set by `sock_timeout` passes.

## See also

- [sock_readline](sock_readline.md)
- [sock_timeout](sock_timeout.md)

---

Part of [TCP](../tcp.md).
