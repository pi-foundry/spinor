# filter

**filter** — The elements a test keeps

## Description

```c
func filter(xs list T, keep func(T) bool) list T
```

Calls `keep` on each element and keeps those for which it gives `true`, in order.

## Parameters

- `xs`: The list.
- `keep`: A function of one element that gives `true` to keep it.

## Return values

A new list.

## Errors

Whatever `keep` throws goes on to the caller unchanged.

## Examples

**Example #1: Using a variable from outside the literal**

```c
int limit = 4;
print(filter([5, 3, 8, 1], func (x int) bool { return x > limit; }));
```

The above example will output:

```text
[5, 8]
```

---

Part of [Collections](../collections.md).
