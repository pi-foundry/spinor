# isalnum

**isalnum** — Whether a char is a letter or a digit

## Description

```c
func isalnum(c char) bool
```

## Parameters

- `c`: The character to test.

## Return values

`true` or `false`.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(isalnum('a'), isalnum('5'), isalnum('_'));
```

The above example will output:

```text
true true false
```

---

Part of [Strings and characters](../strings.md).
