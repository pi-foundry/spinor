# tolower

**tolower** — Lower case for a char or a string

## Description

```c
func tolower(x T) T
```

Takes a `char` or a `string` and returns the same type in lower case.

## Parameters

- `x`: A `char` or a `string`.

## Return values

`x` in lower case, of the same type.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(tolower("ÁRBOL"), tolower('Q'));
```

The above example will output:

```text
árbol q
```

---

Part of [Strings and characters](../strings.md).
