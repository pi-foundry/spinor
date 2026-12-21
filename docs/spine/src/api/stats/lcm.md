# lcm

**lcm** — Least common multiple

## Description

```c
func lcm(a int, b int) int
```

## Parameters

- `a`: The first number.
- `b`: The second number.

## Return values

The smallest number both divide, always 0 or more; 0 if either is 0.

## Errors

Throws an `Error` with area `"math"` when the result does not fit in an `int`.

## Examples

**Example #1**

```c
print(lcm(4, 6), lcm(12, 18));
```

The above example will output:

```text
12 36
```

---

Part of [Statistics](../stats.md).
