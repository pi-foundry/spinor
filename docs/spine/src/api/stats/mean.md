# mean

**mean** — The average of a list of numbers

## Description

```c
func mean(xs list T) float
```

## Parameters

- `xs`: A `list int` or `list float`.

## Return values

The sum divided by the count, as a `float`.

## Errors

Throws an `Error` with area `"math"` for an empty list.

## Examples

**Example #1**

```c
print(mean([1, 2, 3, 4]));
try {
    list float none = [];
    mean(none);
} catch (Error e) {
    print(e.area, e.msg);
}
```

The above example will output:

```text
2.5
math mean of an empty list
```

---

Part of [Statistics](../stats.md).
