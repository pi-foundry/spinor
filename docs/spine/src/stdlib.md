# The standard library

Spine's standard library follows the C standard library first, with a few
picks from PHP and Python where C has nothing. Each area keeps to about 20
functions. Every function is always in scope: there is no module system
and nothing to import. A program cannot define a function or struct with
a stdlib name.

A function that fails throws the built-in
`struct Error { string area; string msg; }`, with the area naming the part
of the library, so a program can catch it:

```c
try {
    // a stdlib call that may fail
} catch (Error e) {
    print(e.area, e.msg);
}
```

## Input and output

From C's `<stdio.h>`, without files for now. `printf` and `scanf` follow the
C standard: the same conversions (`%d %i %u %o %x %X %f %F %e %E %g %G %a
%A %c %s`, and for `scanf` also `%[...]` and `%n`), flags, widths,
precisions and `*`. They were tested against the system's C library on
thousands of cases.

When the format is a string literal, the checker reads it and matches
every conversion with its value, so `printf("%d", "x")` and a missing value
are compile errors. A format made at run time is checked when it runs, and
a mismatch throws an `Error`. `scanf` stores into variables, so each one
takes `&` in front, as in C. This is the only place `&` is allowed.

| Function | Result |
| --- | --- |
| `printf(format, values...)` | Writes the formatted text and returns the number of bytes. |
| `sprintf(format, values...)` | Returns the formatted text as a `string` (no buffer to pass). |
| `scanf(format, &vars...)` | Reads standard input into the variables and returns how many it stored, or `-1` if the input ended first. |
| `sscanf(s, format, &vars...)` | The same, reading the string `s`. |
| `getchar()` | The next character of standard input as an `int`, or `-1` at the end. |
| `putchar(c)` | Writes the `char` `c` and returns its code. |
| `puts(s)` | Writes `s` and a newline. |

A conversion and its value must agree, as in C: `%d %i %u %o %x %X %c`
take an `int` or a `char`, the float conversions take a `float` (write
`(float) n` for an int), and `%s` takes a `string`. For `scanf`, the integer
conversions and `%n` store into an `int`, the float conversions into a
`float`, `%c` into a `char` (or a `string` with a width, like `%3c`), and
`%s` and `%[...]` into a `string`.

```c
{{#include ../../../examples/stdio.spn}}
```

## Math

From C's `<math.h>`. The functions work on floats; an `int` argument turns
into a `float` on its own. As in C, a value outside a function's domain
gives NaN (`sqrt(-1)`), not an error.

| Function | Result |
| --- | --- |
| `sqrt(x)`, `pow(x, y)`, `exp(x)`, `log(x)`, `log10(x)` | Roots, powers and logarithms. |
| `sin(x)`, `cos(x)`, `tan(x)`, `asin(x)`, `acos(x)`, `atan(x)`, `atan2(y, x)` | Trigonometry, in radians. |
| `floor(x)`, `ceil(x)`, `round(x)` | Rounding; `round` takes halves away from zero. |
| `fabs(x)`, `fmod(x, y)`, `hypot(x, y)` | Absolute value, remainder with the sign of `x`, and `sqrt(x*x + y*y)`. |

```c
{{#include ../../../examples/math.spn}}
```

## Coming next

Strings, system and time, collection helpers, files and directories (with
`fprintf`, `fscanf` and the other file functions), and a small TCP and HTTP
library.
