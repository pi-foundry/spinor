# base64_encode

**base64_encode** — Encode text as base64

## Description

```c
func base64_encode(s string) string
```

Uses the standard alphabet with `=` padding, encoding the string's UTF-8 bytes.

## Parameters

- `s`: The text.

## Return values

The base64 text.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(base64_encode("Hello, Spine"));
print(base64_encode("ana:secret"));
```

The above example will output:

```text
SGVsbG8sIFNwaW5l
YW5hOnNlY3JldA==
```

---

Part of [URLs, base64 and hashes](../encoding.md).
