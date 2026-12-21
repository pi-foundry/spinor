# http_get

**http_get** — Fetch a URL

## Description

```c
func http_get(url string) HttpResponse
```

Sends a GET request. `http://` and `https://` both work; certificates are
checked against the system's trusted roots, and `HTTPS_PROXY` and the like
are honored. Redirects are not followed: a `3xx` comes back as it is, with
its `location` header. Any status is a response, not an error.

## Parameters

- `url`: The URL.

## Return values

The `HttpResponse`, with lowercase header names.

## Errors

Throws an `Error` with area `"http"` for a bad URL, a failed connection, or no answer within 30 seconds.

## See also

- [http_post](http_post.md)
- [http_request](http_request.md)

---

Part of [HTTP](../http.md).
