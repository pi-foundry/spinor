# tcp_connect

**tcp_connect** — Connect to a TCP server

## Description

```c
func tcp_connect(host string, port int) Socket
```

## Parameters

- `host`: A name such as `"example.com"` or an address such as `"127.0.0.1"`.
- `port`: The port number.

## Return values

A connected `Socket`.

## Errors

Throws an `Error` with area `"net"` if the connection fails.

## Examples

**Example #1: A line-based echo server and its client**

```c
func handle(c Socket) {
    string? line = sock_readline(c);
    if (line != nil) {
        sock_write(c, "echo: " + line);
    }
    sock_close(c);
    return;
}

func accept_all(listener chan Socket) {
    for (Socket c in listener) {
        spin handle(c);
    }
    return;
}

func main() {
    chan Socket listener = tcp_listen("127.0.0.1:41231");
    spin accept_all(listener);

    Socket c = tcp_connect("127.0.0.1", 41231);
    sock_write(c, "ping\n");
    printf("%s", sock_read(c, 100));
    sock_close(c);
    close(listener);
    return;
}
```

The above example will output:

```text
echo: ping
```

**Example #2: A refused connection**

```c
try {
    tcp_connect("127.0.0.1", 1);
} catch (Error e) {
    print(e.area);
}
```

The above example will output:

```text
net
```

---

Part of [TCP](../tcp.md).
