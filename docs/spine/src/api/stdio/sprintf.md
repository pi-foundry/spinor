# sprintf

**sprintf** — Format text into a string

## Description

```c
func sprintf(format string, args ...any) string
```

Formats like `printf`, but returns the text instead of printing it. Unlike
C, there is no buffer to pass and no way to overflow one.

## Parameters

- `format`: The text, with one conversion for each value.
- `args`: The values, one for each conversion.

## Return values

The formatted text.

## Errors

As for `printf`.

## Examples

**Example #1**

```c
string s = sprintf("%05d %x %o %e", 42, 255, 8, 1234.5);
print(s);
```

The above example will output:

```text
00042 ff 10 1.234500e+03
```

---

Part of [Input and output](../stdio.md).
