# md5

**md5** — The MD5 hash of a string

## Description

```c
func md5(s string) string
```

MD5 is broken for security: use it for checksums and old protocols only, never for passwords or signatures.

## Parameters

- `s`: The text; its UTF-8 bytes are hashed.

## Return values

The hash as 32 lowercase hex digits.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(md5("hello"));
```

The above example will output:

```text
5d41402abc4b2a76b9719d911017c592
```

---

Part of [URLs, base64 and hashes](../encoding.md).
