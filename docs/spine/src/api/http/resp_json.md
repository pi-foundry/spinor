# resp_json

**resp_json** — A JSON response

## Description

```c
func resp_json(status int, x T) HttpResponse
```

## Parameters

- `status`: The HTTP status.
- `x`: Any value with a JSON form: a struct, dict, list ...

## Return values

An `HttpResponse` with `application/json`.

## Errors

Throws an `Error` with area `"json"` if `x` has no JSON form.

## Examples

**Example #1**

```c
HttpResponse r = resp_json(200, {"ok": [1, 2]});
print(r.body);
```

The above example will output:

```text
{"ok":[1,2]}
```

---

Part of [HTTP](../http.md).
