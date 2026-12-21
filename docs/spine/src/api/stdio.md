# Input and output

From C's `<stdio.h>`. `printf` and `scanf` follow the C standard: the same
conversions (`%d %i %u %o %x %X %f %F %e %E %g %G %a %A %c %s`, and for
`scanf` also `%[...]` and `%n`), flags, widths, precisions and `*`.

When the format is a string literal, the checker matches every conversion
with its value, so `printf("%d", "x")` is a compile error. A format made at
run time is checked when it runs, and a mismatch throws an `Error`. The
conversions `%d %i %u %o %x %X %c` take an `int` or a `char`, the float
conversions take a `float`, and `%s` takes a `string`.

The constant `EOF` (`-1`) is what `getchar` and `scanf` give at the end of
input. The `File` versions (`fprintf`, `fgets` ...) are under
[Files and folders](files.md).

## Functions

| Function | Description |
| --- | --- |
| [printf](stdio/printf.md) | Print formatted text |
| [sprintf](stdio/sprintf.md) | Format text into a string |
| [scanf](stdio/scanf.md) | Read formatted input into variables |
| [sscanf](stdio/sscanf.md) | Read formatted values from a string |
| [getchar](stdio/getchar.md) | Read one character |
| [putchar](stdio/putchar.md) | Write one character |
| [puts](stdio/puts.md) | Write a line |
