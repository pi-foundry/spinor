# acos

**acos** — Arccosine

## Description

```c
func acos(x float) float
```

## Parameters

- `x`: A number from -1 to 1.

## Return values

The angle in radians, from 0 to π, whose cosine is `x`; NaN outside -1 to 1.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
printf("%.4f\n", acos(-1));
```

The above example will output:

```text
3.1416
```

---

Part of [Math](../math.md).
