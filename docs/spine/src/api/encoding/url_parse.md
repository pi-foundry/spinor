# url_parse

**url_parse** — Split a URL into its parts

## Description

```c
func url_parse(s string) Url
```

Follows the WHATWG URL rules, the ones browsers use, so it reads URLs the way a browser would.

## Parameters

- `s`: An absolute URL.

## Return values

A `Url`.

## Errors

Throws an `Error` with area `"url"` if `s` is not an absolute URL.

## Examples

**Example #1**

```c
Url u = url_parse("https://ana@example.com:8443/search?q=spine+lang&n=2#top");
print(u.scheme, u.user, u.host, u.port, u.path, u.fragment);
print(u.query, u.params["q"]);
print(url_parse("http://example.com").port);
```

The above example will output:

```text
https ana example.com 8443 /search top
q=spine+lang&n=2 spine lang
80
```

---

Part of [URLs, base64 and hashes](../encoding.md).
