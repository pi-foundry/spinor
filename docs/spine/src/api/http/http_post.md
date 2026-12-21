# http_post

**http_post** — Post a body to a URL

## Description

```c
func http_post(url string, content_type string, body string) HttpResponse
```

## Parameters

- `url`: The URL.
- `content_type`: Such as `"application/json"` or `"application/x-www-form-urlencoded"`.
- `body`: The body.

## Return values

The `HttpResponse`.

## Errors

As for `http_get`.

## See also

- [http_get](http_get.md)
- [http_request](http_request.md)
- [json_encode](../json/json_encode.md)

---

Part of [HTTP](../http.md).
