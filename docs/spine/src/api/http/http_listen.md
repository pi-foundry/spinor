# http_listen

**http_listen** — Start a server that takes every request

## Description

```c
func http_listen(address string) chan HttpRequest
```

A server with no routes, started at once: every request reaches the program, whatever its path or method.

## Parameters

- `address`: As for `http_server`.

## Return values

The `chan HttpRequest`.

## Errors

Throws an `Error` with area `"http"` if the address is taken.

## Examples

**Example #1**

```c
func serve(requests chan HttpRequest) {
    for (HttpRequest r in requests) {
        respond(r, resp_text(200, r.method + " " + r.path));
    }
    return;
}

func main() {
    chan HttpRequest requests = http_listen("127.0.0.1:41233");
    spin serve(requests);
    print(http_get("http://127.0.0.1:41233/any/path?x=1").body);
    close(requests);
    return;
}
```

The above example will output:

```text
GET /any/path
```

---

Part of [HTTP](../http.md).
