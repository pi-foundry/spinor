# log10

**log10** — Base-10 logarithm

## Description

```c
func log10(x float) float
```

## Parameters

- `x`: A number above 0.

## Return values

The logarithm of `x` to base 10.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(log10(1000), log10(2));
```

The above example will output:

```text
3.0 0.3010299956639812
```

---

Part of [Math](../math.md).
