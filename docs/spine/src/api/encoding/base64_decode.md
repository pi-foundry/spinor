# base64_decode

**base64_decode** — Decode base64 into text

## Description

```c
func base64_decode(s string) string
```

Takes the standard or the URL-safe alphabet, with or without padding, and ignores line breaks.

## Parameters

- `s`: The base64 text.

## Return values

The decoded text.

## Errors

Throws an `Error` with area `"base64"` if `s` is not base64, or if the bytes are not UTF-8 text (use `base64_decode_bytes` for binary data).

## Examples

**Example #1**

```c
print(base64_decode("SGVsbG8sIFNwaW5l"));
print(base64_decode("SGVsbG8"));
try {
    base64_decode("/w==");
} catch (Error e) {
    print(e.msg);
}
```

The above example will output:

```text
Hello, Spine
Hello
base64_decode: the bytes are not UTF-8 text; use base64_decode_bytes
```

---

Part of [URLs, base64 and hashes](../encoding.md).
