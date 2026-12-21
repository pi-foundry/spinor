# str_pad

**str_pad** — Pad a string to a width

## Description

```c
func str_pad(s string, width int, pad string) string
```

Adds copies of `pad` until `s` is `width` characters long. A positive
width pads on the right; a negative width pads on the left. A string that
is already long enough comes back unchanged.

## Parameters

- `s`: The string.
- `width`: The width to reach; negative to pad on the left.
- `pad`: The text to pad with.

## Return values

The padded string.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(str_pad("7", -3, "0"), str_pad("ab", 5, "."));
```

The above example will output:

```text
007 ab...
```

---

Part of [Strings and characters](../strings.md).
