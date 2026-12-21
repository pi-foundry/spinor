# insert

**insert** — Put an element at a position, in place

## Description

```c
func insert(xs &list T, i int, x T)
```

## Parameters

- `xs`: A list variable, field or element; it changes.
- `i`: The position, from 0 to `len(xs)`; `len(xs)` adds at the end.
- `x`: The element.

## Return values

Nothing.

## Errors

Throws an `Error` with area `"list"` when `i` is out of range.

## Examples

**Example #1**

```c
list int xs = [3, 1, 2];
insert(xs, 0, 9);
print(xs);
```

The above example will output:

```text
[9, 3, 1, 2]
```

---

Part of [Collections](../collections.md).
