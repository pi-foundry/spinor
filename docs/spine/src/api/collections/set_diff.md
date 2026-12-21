# set_diff

**set_diff** — Elements in the first set only

## Description

```c
func set_diff(a set T, b set T) set T
```

## Parameters

- `a`: The set to take elements from.
- `b`: The set of elements to leave out.

## Return values

A new set with the elements of `a` that are not in `b`.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(set_diff({1, 2, 3}, {2, 3, 4}));
```

The above example will output:

```text
{1}
```

---

Part of [Collections](../collections.md).
