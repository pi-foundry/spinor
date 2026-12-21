# values

**values** — A dict's values

## Description

```c
func values(d dict K V) list V
```

## Parameters

- `d`: The dict.

## Return values

The values as a list, in the order of their keys.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(values({"b": 2, "a": 1}));
```

The above example will output:

```text
[1, 2]
```

---

Part of [Collections](../collections.md).
