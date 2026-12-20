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
{{#include ../../../../examples/math.spn}}
```

## Coming next

Input and output with C-compatible `printf` and `scanf`, strings, system
and time, collection helpers, files and directories, and a small TCP and
HTTP library.
