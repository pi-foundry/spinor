# set_inter

**set_inter** — Elements in both sets

## Description

```c
func set_inter(a set T, b set T) set T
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
print(set_inter({1, 2, 3}, {2, 3, 4}));
```

The above example will output:

```text
{2, 3}
```

---

Part of [Collections](../collections.md).
