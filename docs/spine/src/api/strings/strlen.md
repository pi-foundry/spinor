# strlen

**strlen** — The number of characters in a string

## Description

```c
func strlen(s string) int
```

Counts characters, not bytes, so `"señor"` has 5. The built-in `len` does the same for a string.

## Parameters

- `s`: The string.

## Return values

The number of characters.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(strlen("señor"), strlen(""));
```

The above example will output:

```text
5 0
```

---

Part of [Strings and characters](../strings.md).
