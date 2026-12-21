# stddev

**stddev** — The sample standard deviation

## Description

```c
func stddev(xs list T) float
```

The square root of `variance`.

## Parameters

- `xs`: A `list int` or `list float` with at least 2 numbers.

## Return values

The sample standard deviation.

## Errors

Throws an `Error` with area `"math"` for fewer than 2 numbers.

## Examples

**Example #1**

```c
printf("%.3f\n", stddev([2, 4, 4, 4, 5, 5, 7, 9]));
```

The above example will output:

```text
2.138
```

---

Part of [Statistics](../stats.md).
