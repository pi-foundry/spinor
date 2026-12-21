# isspace

**isspace** — Whether a char is white space

## Description

```c
func isspace(c char) bool
```

Spaces, tabs, newlines and the other white-space characters count.

## Parameters

- `c`: The character to test.

## Return values

`true` or `false`.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(isspace(' '), isspace('\t'), isspace('x'));
```

The above example will output:

```text
true true false
```

---

Part of [Strings and characters](../strings.md).
