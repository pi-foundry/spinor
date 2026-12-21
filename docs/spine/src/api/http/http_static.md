# http_static

**http_static** — Serve a folder of files

## Description

```c
func http_static(s HttpServer, prefix string, folder string)
```

Serves the files of `folder` under the path `prefix`, with content types from their names, without involving the program. A path that would leave the folder (`..`, encoded or not) gets `404`.

## Parameters

- `s`: The server, before `http_start`.
- `prefix`: The path the files appear under, such as `"/static"`.
- `folder`: The folder on disk.

## Return values

Nothing.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
func main() {
    mkdir("public");
    file_put_contents("public/hello.txt", "static hello");
    HttpServer s = http_server("127.0.0.1:0");
    http_static(s, "/static", "public");
    chan HttpRequest requests = http_start(s);
    HttpResponse r = http_get("http://" + http_address(s) + "/static/hello.txt");
    print(r.status, r.body);
    http_stop(s, 1000);
    remove("public/hello.txt");
    rmdir("public");
    return;
}
```

The above example will output:

```text
200 static hello
```

---

Part of [HTTP](../http.md).
