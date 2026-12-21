# base64_encode_bytes

**base64_encode_bytes** — Encode binary data as base64

## Description

```c
func base64_encode_bytes(bytes list int) string
```

## Parameters

- `bytes`: The bytes, as a `list int` of values from 0 to 255.

## Return values

The base64 text.

## Errors

Throws an `Error` with area `"base64"` if a value is outside 0 to 255.

## Examples

**Example #1**

```c
print(base64_encode_bytes([0, 255, 16]));
```

The above example will output:

```text
AP8Q
```

---

Part of [URLs, base64 and hashes](../encoding.md).
