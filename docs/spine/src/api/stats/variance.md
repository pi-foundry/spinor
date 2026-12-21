# variance

**variance** — The sample variance

## Description

```c
func variance(xs list T) float
```

Divides by n - 1, as Python's `statistics.variance` and spreadsheet `VAR.S` do.

## Parameters

- `xs`: A `list int` or `list float` with at least 2 numbers.

## Return values

The sample variance.

## Errors

Throws an `Error` with area `"math"` for fewer than 2 numbers.

## Examples

**Example #1**

```c
print(variance([2, 4, 4, 4, 5, 5, 7, 9]));
```

The above example will output:

```text
4.571428571428571
```

---

Part of [Statistics](../stats.md).
