# isalpha

**isalpha** — Whether a char is a letter

## Description

```c
func isalpha(c char) bool
```

Letters of any alphabet count, so `ñ` and `é` are letters.

## Parameters

- `c`: The character to test.

## Return values

`true` or `false`.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(isalpha('a'), isalpha('ñ'), isalpha('3'));
```

The above example will output:

```text
true true false
```

---

Part of [Strings and characters](../strings.md).
