# reverse

**reverse** — Reverse a list in place

## Description

```c
func reverse(xs &list T)
```

## Parameters

- `xs`: A list variable, field or element; it changes.

## Return values

Nothing.

## Errors

None: this function does not throw.

## Examples

**Example #1: Sorting from largest to smallest**

```c
list int xs = [3, 9, 1];
sort(xs);
reverse(xs);
print(xs);
```

The above example will output:

```text
[9, 3, 1]
```

---

Part of [Collections](../collections.md).
