# respond

**respond** — Answer a request

## Description

```c
func respond(req HttpRequest, resp HttpResponse) bool
```

Can be called from any spin. Each request takes one answer.

## Parameters

- `req`: The request.
- `resp`: The answer.

## Return values

`true`, or `false` if the request was answered already or its time ran out.

## Errors

None: this function does not throw.

## See also

- [resp_text](resp_text.md)
- [resp_json](resp_json.md)
- [http_start](http_start.md)

---

Part of [HTTP](../http.md).
