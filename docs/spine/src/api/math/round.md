# round

**round** — Round to the nearest whole number

## Description

```c
func round(x float) float
```

## Parameters

- `x`: The number.

## Return values

The nearest whole number as a `float`; halves go away from zero, as in C.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(round(2.5), round(-2.5), round(2.4));
```

The above example will output:

```text
3.0 -3.0 2.0
```

---

Part of [Math](../math.md).
