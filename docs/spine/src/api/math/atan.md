# atan

**atan** — Arctangent

## Description

```c
func atan(x float) float
```

## Parameters

- `x`: Any number.

## Return values

The angle in radians, from -π/2 to π/2, whose tangent is `x`.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
printf("%.4f\n", atan(1) * 4);
```

The above example will output:

```text
3.1416
```

---

Part of [Math](../math.md).
