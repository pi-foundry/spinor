# http_server

**http_server** — Make a web server to set up

## Description

```c
func http_server(address string) HttpServer
```

Makes a server that is not listening yet. Add routes with `http_route`, files with `http_static`, then call `http_start`.

## Parameters

- `address`: `"127.0.0.1:8080"`, `":8080"` for every interface, or `"127.0.0.1:0"` for any free port.

## Return values

An `HttpServer`.

## Errors

Throws an `Error` with area `"http"` for a malformed address.

## Examples

**Example #1: A small JSON API, tested by its own client**

```c
struct Item {
    string name;
    int qty;
}

func serve(requests chan HttpRequest) {
    for (HttpRequest r in requests) {
        if (r.route == "/hello/{name}") {
            respond(r, resp_text(200, "Hello, " + r.params["name"] + "!"));
        } else if (r.route == "/items") {
            Item it = json_decode(r.body);
            respond(r, resp_json(201, {"saved": it.name}));
        }
    }
    return;
}

func main() {
    HttpServer s = http_server("127.0.0.1:0");
    http_route(s, "GET", "/hello/{name}");
    http_route(s, "POST", "/items");
    spin serve(http_start(s));

    string base = "http://" + http_address(s);
    HttpResponse r = http_get(base + "/hello/Ana");
    print(r.status, r.body);
    r = http_post(base + "/items", "application/json", json_encode(Item{name: "pen", qty: 2}));
    print(r.status, r.body);
    print(http_get(base + "/missing").status);
    http_stop(s, 1000);
    return;
}
```

The above example will output:

```text
200 Hello, Ana!
201 {"saved":"pen"}
404
```

---

Part of [HTTP](../http.md).
