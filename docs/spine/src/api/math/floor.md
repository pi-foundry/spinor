# floor

**floor** — Round down

## Description

```c
func floor(x float) float
```

## Parameters

- `x`: The number.

## Return values

The largest whole number not above `x`, as a `float`. Write `(int) floor(x)` for an int.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(floor(2.7), floor(-2.1));
```

The above example will output:

```text
2.0 -3.0
```

---

Part of [Math](../math.md).
