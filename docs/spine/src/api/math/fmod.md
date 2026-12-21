# fmod

**fmod** — Remainder of a division of floats

## Description

```c
func fmod(x float, y float) float
```

## Parameters

- `x`: The number to divide.
- `y`: The number to divide by.

## Return values

The remainder of `x / y`, with the sign of `x`, as in C.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(fmod(7.5, 2), fmod(-7.5, 2));
```

The above example will output:

```text
1.5 -1.5
```

---

Part of [Math](../math.md).
