# sock_timeout

**sock_timeout** — Set a deadline for reads and writes

## Description

```c
func sock_timeout(s Socket, ms int)
```

Every later read and write on `s` must finish within `ms`, or it throws "timed out". A timeout keeps a server from waiting forever on a client that never sends.

## Parameters

- `s`: The socket.
- `ms`: The limit for each call in milliseconds; 0 for none.

## Return values

Nothing.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
func main() {
    chan Socket listener = tcp_listen("127.0.0.1:41232");
    Socket c = tcp_connect("127.0.0.1", 41232);
    sock_timeout(c, 100);
    try {
        sock_read(c, 10);
    } catch (Error e) {
        print(e.area, e.msg);
    }
    close(listener);
    return;
}
```

The above example will output:

```text
net sock_read: timed out after 100 ms
```

---

Part of [TCP](../tcp.md).
