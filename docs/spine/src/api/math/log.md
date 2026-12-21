# log

**log** — Natural logarithm

## Description

```c
func log(x float) float
```

## Parameters

- `x`: A number above 0.

## Return values

The logarithm of `x` to base e; `-inf` for 0 and NaN below it.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(log(M_E), log(1));
```

The above example will output:

```text
1.0 0.0
```

---

Part of [Math](../math.md).
