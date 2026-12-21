# min

**min** — The smallest element

## Description

```c
func min(xs list T) T
```

## Parameters

- `xs`: A list of numbers, chars, strings, or other values `sort` can order.

## Return values

The smallest element.

## Errors

Throws an `Error` with area `"list"` on an empty list.

## Examples

**Example #1**

```c
print(min([4, 2, 8]), min(["pear", "apple"]));
```

The above example will output:

```text
2 apple
```

---

Part of [Collections](../collections.md).
