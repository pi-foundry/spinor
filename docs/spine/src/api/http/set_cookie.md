# set_cookie

**set_cookie** — Add a cookie to a response

## Description

```c
func set_cookie(r &HttpResponse, name string, value string, options string)
```

Changes `r` in place, adding a `Set-Cookie` header. The value is encoded as needed.

## Parameters

- `r`: A response variable; it changes.
- `name`: The cookie's name.
- `value`: Its value.
- `options`: Cookie attributes, such as `"Path=/; HttpOnly; Max-Age=3600"`; `""` for none.

## Return values

Nothing.

## Errors

Throws an `Error` with area `"http"` for a malformed name or options.

## Examples

**Example #1**

```c
HttpResponse r = resp_redirect("/");
set_cookie(r, "sid", "abc123", "Path=/; HttpOnly");
print(r.cookies);
```

The above example will output:

```text
["sid=abc123; HttpOnly; Path=/"]
```

---

Part of [HTTP](../http.md).
