# resp_redirect

**resp_redirect** — Send the browser to another URL

## Description

```c
func resp_redirect(url string) HttpResponse
```

Answers `303 See Other`: after a form is posted, the browser loads `url` with a GET, so reloading the page does not post the form again.

## Parameters

- `url`: Where to go: a path such as `"/"` or a full URL.

## Return values

An `HttpResponse` with status 303 and a `Location` header.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
HttpResponse r = resp_redirect("/thanks");
print(r.status, r.headers["Location"]);
```

The above example will output:

```text
303 /thanks
```

---

Part of [HTTP](../http.md).
