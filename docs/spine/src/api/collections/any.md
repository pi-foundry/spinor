# any

**any** — Whether a test holds for some element

## Description

```c
func any(xs list T, test func(T) bool) bool
```

Stops at the first element for which `test` gives `true`.

## Parameters

- `xs`: The list.
- `test`: A function of one element.

## Return values

`true` if `test` gives `true` for at least one element; `false` for an empty list.

## Errors

Whatever `test` throws goes on to the caller unchanged.

## Examples

**Example #1**

```c
print(any([5, 3, 8], func (x int) bool { return x > 7; }));
```

The above example will output:

```text
true
```

---

Part of [Collections](../collections.md).
