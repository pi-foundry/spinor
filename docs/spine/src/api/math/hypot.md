# hypot

**hypot** — Length of a right triangle's longest side

## Description

```c
func hypot(x float, y float) float
```

## Parameters

- `x`: One side.
- `y`: The other side.

## Return values

`sqrt(x*x + y*y)`, computed without overflow on large values.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(hypot(3, 4));
```

The above example will output:

```text
5.0
```

---

Part of [Math](../math.md).
