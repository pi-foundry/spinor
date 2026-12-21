# ceil

**ceil** — Round up

## Description

```c
func ceil(x float) float
```

## Parameters

- `x`: The number.

## Return values

The smallest whole number not below `x`, as a `float`.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(ceil(2.1), ceil(-2.7));
```

The above example will output:

```text
3.0 -2.0
```

---

Part of [Math](../math.md).
