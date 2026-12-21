# index_of

**index_of** — The position of an element

## Description

```c
func index_of(xs list T, x T) int?
```

## Parameters

- `xs`: The list.
- `x`: The element to find.

## Return values

The position of the first `x` as an `int?`, or `nil` if it is not there.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(index_of([5, 6, 7], 7), index_of([5], 1));
```

The above example will output:

```text
2 nil
```

---

Part of [Collections](../collections.md).
