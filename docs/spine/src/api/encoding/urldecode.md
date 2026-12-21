# urldecode

**urldecode** — Decode URL-encoded text

## Description

```c
func urldecode(s string) string
```

The reverse of `urlencode`: `+` becomes a space and `%XX` becomes its byte. Bytes that are not UTF-8 become `�`.

## Parameters

- `s`: The encoded text.

## Return values

The decoded text.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(urldecode("fish+%26+chips"), urldecode("caf%C3%A9"));
```

The above example will output:

```text
fish & chips café
```

---

Part of [URLs, base64 and hashes](../encoding.md).
