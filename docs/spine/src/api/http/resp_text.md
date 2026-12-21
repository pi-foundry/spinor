# resp_text

**resp_text** — A plain-text response

## Description

```c
func resp_text(status int, body string) HttpResponse
```

## Parameters

- `status`: The HTTP status, such as 200.
- `body`: The text.

## Return values

An `HttpResponse` with `text/plain; charset=utf-8`.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
HttpResponse r = resp_text(404, "not here");
print(r.status, r.headers["Content-Type"], r.body);
```

The above example will output:

```text
404 text/plain; charset=utf-8 not here
```

---

Part of [HTTP](../http.md).
