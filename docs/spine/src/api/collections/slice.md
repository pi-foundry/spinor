# slice

**slice** — Part of a list

## Description

```c
func slice(xs list T, start int, end int) list T
```

As Python's `xs[start:end]`: from `start` up to, not including, `end`. Negative positions count from the end, and positions past the end are cut to fit.

## Parameters

- `xs`: The list.
- `start`: The first position to take.
- `end`: The position to stop before.

## Return values

A new list.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
list int xs = [1, 2, 3, 4, 5];
print(slice(xs, 1, 3), slice(xs, -2, 5), slice(xs, 3, 100));
```

The above example will output:

```text
[2, 3] [4, 5] [4, 5]
```

---

Part of [Collections](../collections.md).
