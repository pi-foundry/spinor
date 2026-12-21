# gcd

**gcd** — Greatest common divisor

## Description

```c
func gcd(a int, b int) int
```

## Parameters

- `a`: The first number.
- `b`: The second number.

## Return values

The largest number that divides both, always 0 or more; `gcd(0, 0)` is 0.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(gcd(12, 18), gcd(-4, 6), gcd(7, 0));
```

The above example will output:

```text
6 2 7
```

---

Part of [Statistics](../stats.md).
