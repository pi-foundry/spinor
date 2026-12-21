# resp_bytes

**resp_bytes** — A binary response

## Description

```c
func resp_bytes(status int, content_type string, bytes list int) HttpResponse
```

## Parameters

- `status`: The HTTP status.
- `content_type`: Such as `"image/png"`.
- `bytes`: The body, as a `list int` of values from 0 to 255.

## Return values

An `HttpResponse` with that content type.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
HttpResponse r = resp_bytes(200, "application/octet-stream", [0, 1, 255]);
print(r.bytes);
```

The above example will output:

```text
[0, 1, 255]
```

---

Part of [HTTP](../http.md).
