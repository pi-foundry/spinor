# has

**has** — Whether a collection holds a value

## Description

```c
func has(xs T, x E) bool
```

Whether a list or set holds `x`, whether a dict has the key `x`, or
whether a string contains the string `x`.

## Parameters

- `xs`: A list, set, dict or string.
- `x`: The element, key or part to look for.

## Return values

`true` or `false`.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(has([1, 2, 3], 2), has({"a": 1}, "b"), has("spinor", "pin"));
```

The above example will output:

```text
true false true
```

---

Part of [Built-ins](../builtins.md).
