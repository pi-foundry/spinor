# sin

**sin** — Sine

## Description

```c
func sin(x float) float
```

## Parameters

- `x`: An angle in radians.

## Return values

The sine of `x`, from -1 to 1.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(sin(0), sin(M_PI / 2));
```

The above example will output:

```text
0.0 1.0
```

---

Part of [Math](../math.md).
