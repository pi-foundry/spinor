# count

**count** — How many times an element appears

## Description

```c
func count(xs list T, x T) int
```

## Parameters

- `xs`: The list.
- `x`: The element to count.

## Return values

The count, 0 or more.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(count([1, 2, 1, 1], 1), count(["a"], "b"));
```

The above example will output:

```text
3 0
```

---

Part of [Collections](../collections.md).
