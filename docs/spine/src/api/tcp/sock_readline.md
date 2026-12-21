# sock_readline

**sock_readline** — Read one line

## Description

```c
func sock_readline(s Socket) string?
```

Like `fgets` for a socket: waits for a whole line.

## Parameters

- `s`: The socket.

## Return values

The line with its newline (the last line may have none), or `nil` at the end of the stream.

## Errors

Throws an `Error` with area `"net"` if the connection fails or times out.

## See also

- [sock_read](sock_read.md)
- [fgets](../files/fgets.md)

---

Part of [TCP](../tcp.md).
