# str_repeat

**str_repeat** — Repeat a string

## Description

```c
func str_repeat(s string, n int) string
```

## Parameters

- `s`: The string.
- `n`: How many times, 0 or more.

## Return values

`s` repeated `n` times.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(str_repeat("ab", 3));
print(str_repeat("-", 10));
```

The above example will output:

```text
ababab
----------
```

---

Part of [Strings and characters](../strings.md).
