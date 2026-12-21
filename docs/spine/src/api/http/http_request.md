# http_request

**http_request** — Send any HTTP request

## Description

```c
func http_request(method string, url string, headers dict string string, body string, timeout_ms int) HttpResponse
```

## Parameters

- `method`: `GET`, `POST`, `PUT`, `PATCH`, `DELETE` ...
- `url`: The URL.
- `headers`: Request headers.
- `body`: The body; `""` for none.
- `timeout_ms`: The time limit; 0 for 30 s.

## Return values

The `HttpResponse`.

## Errors

As for `http_get`, with this time limit.

## Examples

**Example #1**

```c
func main() {
    HttpServer s = http_server("127.0.0.1:0");
    http_route(s, "POST", "/items");
    chan HttpRequest requests = http_start(s);
    HttpResponse r = http_request("DELETE", "http://" + http_address(s) + "/items",
                                  {"Accept": "application/json"}, "", 5000);
    print(r.status, r.headers["allow"]);
    http_stop(s, 1000);
    return;
}
```

The above example will output:

```text
405 POST
```

---

Part of [HTTP](../http.md).
