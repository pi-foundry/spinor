# atan2

**atan2** — Arctangent of y/x, by quadrant

## Description

```c
func atan2(y float, x float) float
```

## Parameters

- `y`: The y coordinate.
- `x`: The x coordinate.

## Return values

The angle in radians, from -π to π, of the point (`x`, `y`). Unlike `atan(y / x)`, it knows the quadrant and works when `x` is 0.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
printf("%.4f %.4f\n", atan2(1, 1), atan2(1, -1));
```

The above example will output:

```text
0.7854 2.3562
```

---

Part of [Math](../math.md).
