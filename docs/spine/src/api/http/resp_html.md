# resp_html

**resp_html** — An HTML response

## Description

```c
func resp_html(status int, body string) HttpResponse
```

## Parameters

- `status`: The HTTP status.
- `body`: The HTML, often from `render`.

## Return values

An `HttpResponse` with `text/html; charset=utf-8`.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
HttpResponse r = resp_html(200, render_string("<h1>{{ t }}</h1>", {"t": "Hi & bye"}));
print(r.body);
```

The above example will output:

```text
<h1>Hi &amp; bye</h1>
```

---

Part of [HTTP](../http.md).
