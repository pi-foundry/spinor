# toupper

**toupper** — Upper case for a char or a string

## Description

```c
func toupper(x T) T
```

Takes a `char` or a `string` and returns the same type in upper case. Letters beyond ASCII work too.

## Parameters

- `x`: A `char` or a `string`.

## Return values

`x` in upper case, of the same type.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(toupper("señor"), toupper('q'));
```

The above example will output:

```text
SEÑOR Q
```

---

Part of [Strings and characters](../strings.md).
