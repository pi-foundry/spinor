# percentile

**percentile** — The value below which a percentage of the data falls

## Description

```c
func percentile(xs list T, p float) float
```

Uses method R-8 of Hyndman and Fan, which falls between data points when
the percentile does not land on one. `percentile(xs, 50)` is the median.

## Parameters

- `xs`: A `list int` or `list float`; it does not need to be sorted.
- `p`: The percentage, from 0 to 100.

## Return values

The percentile, as a `float`.

## Errors

Throws an `Error` with area `"math"` for an empty list or a `p` outside 0 to 100.

## Examples

**Example #1: Response times**

```c
list int ms = [12, 15, 11, 90, 14, 13, 16, 12, 18, 250];
printf("p50 %.1f ms, p90 %.1f ms\n", percentile(ms, 50), percentile(ms, 90));
```

The above example will output:

```text
p50 14.5 ms, p90 191.3 ms
```

---

Part of [Statistics](../stats.md).
