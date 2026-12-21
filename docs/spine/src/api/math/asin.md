# asin

**asin** — Arcsine

## Description

```c
func asin(x float) float
```

## Parameters

- `x`: A number from -1 to 1.

## Return values

The angle in radians, from -π/2 to π/2, whose sine is `x`; NaN outside -1 to 1.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
printf("%.4f\n", asin(1));
```

The above example will output:

```text
1.5708
```

---

Part of [Math](../math.md).
