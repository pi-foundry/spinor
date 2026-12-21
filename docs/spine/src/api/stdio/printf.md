# printf

**printf** — Print formatted text

## Description

```c
func printf(format string, args ...any) int
```

Writes `format` to standard output, with each conversion (`%d`, `%s` ...)
replaced by the next value, exactly as C's `printf` does. No newline is
added: end the format with `\n`.

## Parameters

- `format`: The text, with one conversion for each value.
- `args`: The values, one for each conversion.

## Return values

The number of bytes written.

## Errors

A format made at run time that does not match its values throws an `Error` with area `"format"`. With a literal format, the mismatch is a compile error.

## Examples

**Example #1: Widths, precision and alignment**

```c
int n = printf("%5.2f|%-4d|%s\n", 3.14159, 42, "ok");
printf("%d bytes\n", n);
```

The above example will output:

```text
 3.14|42  |ok
14 bytes
```

---

Part of [Input and output](../stdio.md).
