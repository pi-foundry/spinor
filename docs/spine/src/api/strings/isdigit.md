# isdigit

**isdigit** — Whether a char is a digit

## Description

```c
func isdigit(c char) bool
```

Only `0` to `9` count, as in C.

## Parameters

- `c`: The character to test.

## Return values

`true` or `false`.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(isdigit('7'), isdigit('x'));
```

The above example will output:

```text
true false
```

---

Part of [Strings and characters](../strings.md).
