# sum

**sum** — The total of a list of numbers

## Description

```c
func sum(xs list T) T
```

## Parameters

- `xs`: A `list int` or `list float`.

## Return values

The total, of the list's element type; 0 for an empty list.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(sum([1, 2, 3]), sum([1.5, 2.5]));
```

The above example will output:

```text
6 4.0
```

---

Part of [Collections](../collections.md).
