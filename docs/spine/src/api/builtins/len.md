# len

**len** — The length of a string, collection or channel

## Description

```c
func len(x T) int
```

The number of characters in a string (not bytes), the number of elements in
a list, set or dict, or the number of values waiting in a channel.

## Parameters

- `x`: A string, list, set, dict or channel.

## Return values

The length, 0 or more.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(len("señor"), len([1, 2, 3]), len({"a": 1}));
```

The above example will output:

```text
5 3 1
```

---

Part of [Built-ins](../builtins.md).
