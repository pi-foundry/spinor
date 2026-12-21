# append

**append** — A list or set with one more element

## Description

```c
func append(xs list T, x T) list T
```

Returns a copy of the list `xs` with `x` added at the end, or a copy of a
set with `x` in it. The variable does not change unless you assign the
result back, as in Go: `xs = append(xs, x);`.

## Parameters

- `xs`: A list or a set.
- `x`: The element to add.

## Return values

The new list or set.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
list int xs = [1, 2];
xs = append(xs, 3);
set string s = {"a"};
s = append(s, "b");
print(xs, s);
```

The above example will output:

```text
[1, 2, 3] {"a", "b"}
```

---

Part of [Built-ins](../builtins.md).
