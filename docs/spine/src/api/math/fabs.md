# fabs

**fabs** — Absolute value of a float

## Description

```c
func fabs(x float) float
```

## Parameters

- `x`: The number.

## Return values

`x` without its sign. For ints, use `abs`.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(fabs(-3.5));
```

The above example will output:

```text
3.5
```

---

Part of [Math](../math.md).
