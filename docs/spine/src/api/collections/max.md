# max

**max** — The largest element

## Description

```c
func max(xs list T) T
```

## Parameters

- `xs`: A list of numbers, chars, strings, or other values `sort` can order.

## Return values

The largest element.

## Errors

Throws an `Error` with area `"list"` on an empty list.

## Examples

**Example #1**

```c
print(max([4, 2, 8]), max(["a", "c", "b"]));
```

The above example will output:

```text
8 c
```

---

Part of [Collections](../collections.md).
