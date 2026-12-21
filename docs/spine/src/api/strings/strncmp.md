# strncmp

**strncmp** — Compare the start of two strings

## Description

```c
func strncmp(a string, b string, n int) int
```

Like `strcmp`, comparing only the first `n` characters.

## Parameters

- `a`: The first string.
- `b`: The second string.
- `n`: How many characters to compare.

## Return values

Below, at or above 0, as for `strcmp`.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(strncmp("spinor", "spine", 4), strncmp("spinor", "spine", 5));
```

The above example will output:

```text
0 10
```

---

Part of [Strings and characters](../strings.md).
