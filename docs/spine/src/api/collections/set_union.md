# set_union

**set_union** — Elements in either set

## Description

```c
func set_union(a set T, b set T) set T
```

## Parameters

- `a`: The first set.
- `b`: The second set.

## Return values

A new set.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(set_union({1, 2, 3}, {2, 3, 4}));
```

The above example will output:

```text
{1, 2, 3, 4}
```

---

Part of [Collections](../collections.md).
