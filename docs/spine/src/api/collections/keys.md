# keys

**keys** — A dict's keys

## Description

```c
func keys(d dict K V) list K
```

## Parameters

- `d`: The dict.

## Return values

The keys as a list, in sorted order.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(keys({"b": 2, "a": 1}));
```

The above example will output:

```text
["a", "b"]
```

---

Part of [Collections](../collections.md).
