# abs

**abs** — Absolute value of an int

## Description

```c
func abs(n int) int
```

For floats, use `fabs`.

## Parameters

- `n`: The number.

## Return values

`n` without its sign.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(abs(-5), abs(3));
```

The above example will output:

```text
5 3
```

---

Part of [System and time](../system.md).
