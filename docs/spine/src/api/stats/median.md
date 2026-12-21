# median

**median** — The middle value

## Description

```c
func median(xs list T) float
```

## Parameters

- `xs`: A `list int` or `list float`; it does not need to be sorted.

## Return values

The middle value; for an even count, the mean of the two middle values.

## Errors

Throws an `Error` with area `"math"` for an empty list.

## Examples

**Example #1**

```c
print(median([5, 1, 3]), median([1, 2, 3, 4]));
```

The above example will output:

```text
3.0 2.5
```

---

Part of [Statistics](../stats.md).
