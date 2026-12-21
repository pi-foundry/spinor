# base64_decode_bytes

**base64_decode_bytes** — Decode base64 into binary data

## Description

```c
func base64_decode_bytes(s string) list int
```

## Parameters

- `s`: The base64 text.

## Return values

The bytes, as a `list int`.

## Errors

Throws an `Error` with area `"base64"` if `s` is not base64.

## Examples

**Example #1**

```c
print(base64_decode_bytes("AP8Q"));
```

The above example will output:

```text
[0, 255, 16]
```

---

Part of [URLs, base64 and hashes](../encoding.md).
