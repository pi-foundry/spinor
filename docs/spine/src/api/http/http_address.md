# http_address

**http_address** — Where a server listens

## Description

```c
func http_address(s HttpServer) string
```

Useful with port 0, which picks any free port.

## Parameters

- `s`: The started server.

## Return values

The address with the real port, such as `"127.0.0.1:41733"`.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
func main() {
    HttpServer s = http_server("127.0.0.1:0");
    chan HttpRequest requests = http_start(s);
    print(strncmp(http_address(s), "127.0.0.1:", 10) == 0);
    http_stop(s, 1000);
    return;
}
```

The above example will output:

```text
true
```

---

Part of [HTTP](../http.md).
