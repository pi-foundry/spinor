# all

**all** — Whether a test holds for every element

## Description

```c
func all(xs list T, test func(T) bool) bool
```

Stops at the first element for which `test` gives `false`.

## Parameters

- `xs`: The list.
- `test`: A function of one element.

## Return values

`true` if `test` gives `true` for every element; `true` for an empty list.

## Errors

Whatever `test` throws goes on to the caller unchanged.

## Examples

**Example #1**

```c
print(all(["ana", "eva"], func (s string) bool { return strlen(s) == 3; }));
```

The above example will output:

```text
true
```

---

Part of [Collections](../collections.md).
