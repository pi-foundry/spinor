# strcat

**strcat** — Join two strings

## Description

```c
func strcat(a string, b string) string
```

Returns `a` followed by `b`. `a + b` does the same.

## Parameters

- `a`: The first string.
- `b`: The string to add after it.

## Return values

The joined string. `a` does not change.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(strcat("spin", "or"));
```

The above example will output:

```text
spinor
```

---

Part of [Strings and characters](../strings.md).
