# url_join

**url_join** — Follow a link from a page's URL

## Description

```c
func url_join(base string, ref string) string
```

Reads `ref` relative to `base`, as a browser does when it follows a link on the page at `base`.

## Parameters

- `base`: The absolute URL of the page.
- `ref`: The link: absolute, or relative such as `../c.html` or `/root`.

## Return values

The absolute URL.

## Errors

Throws an `Error` with area `"url"` if `base` is not an absolute URL.

## Examples

**Example #1**

```c
print(url_join("https://example.com/docs/a/b.html", "../c.html"));
print(url_join("https://example.com/x/", "/root"));
```

The above example will output:

```text
https://example.com/docs/c.html
https://example.com/root
```

---

Part of [URLs, base64 and hashes](../encoding.md).
