# map

**map** — Apply a function to each element

## Description

```c
func map(xs list T, f func(T) U) list U
```

Calls `f` on each element, in order, and collects the results. The result's element type is `f`'s result type, so `map` can turn ints into strings.

## Parameters

- `xs`: The list.
- `f`: A function of one element, usually a `func` literal.

## Return values

A new list of the results.

## Errors

Whatever `f` throws goes on to the caller unchanged.

## Examples

**Example #1**

```c
list int xs = [5, 3, 8];
print(map(xs, func (x int) int { return x * 10; }));
print(map(xs, func (x int) string { return sprintf("#%d", x); }));
```

The above example will output:

```text
[50, 30, 80]
["#5", "#3", "#8"]
```

---

Part of [Collections](../collections.md).
