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
a mismatch throws an `Error`. `scanf` stores into variables. They may
have `&` in front, as in C, so C lines paste unchanged: `scanf("%d", &n)`
and `scanf("%d", n)` do the same. This is the only place `&` is allowed.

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

## Strings and characters

From C's `<string.h>` and `<ctype.h>`, plus seven PHP picks. Strings are
values, so nothing changes a string in place: `strcat` and the others
return a new one. Positions count characters, not bytes, and start at 0.
The character tests and case changes know letters beyond ASCII, so `ñ` is
a letter and `toupper("señor")` is `"SEÑOR"`; `isdigit` is `0` to `9` only.

| Function | Result |
| --- | --- |
| `strlen(s)` | The number of characters. |
| `strcmp(a, b)`, `strncmp(a, b, n)` | Below, at or above 0, as in C; `strncmp` compares the first `n` characters. |
| `strchr(s, c)`, `strrchr(s, c)` | The position of the first or last `c`, as an `int?`: `nil` if there is none. |
| `strstr(s, part)` | The position of `part`, or `nil`. |
| `strcat(a, b)` | `a` followed by `b` (`a + b` does the same). |
| `toupper(x)`, `tolower(x)` | A char or a whole string, in upper or lower case. |
| `isdigit(c)`, `isalpha(c)`, `isalnum(c)`, `isspace(c)`, `isupper(c)`, `islower(c)` | Tests on a `char`. |
| `substr(s, start, length)` | Part of `s`, as in PHP: a negative start counts from the end, and a negative length leaves that many characters off the end. |
| `str_replace(search, with, s)` | Every `search` in `s` replaced by `with`. |
| `str_repeat(s, n)` | `s` repeated `n` times. |
| `str_pad(s, width, pad)` | Pads on the right to `width` characters; a negative width pads on the left: `str_pad("7", -3, "0")` is `"007"`. |
| `trim(s)` | Without spaces, tabs and newlines at both ends. |
| `explode(sep, s)`, `implode(sep, parts)` | Split a string at each `sep` into a `list string`, and join one back. |

```c
{{#include ../../../examples/strings.spn}}
```

## System and time

From C's `<stdlib.h>` and `<time.h>`. Times are Unix seconds in an `int`.
`localtime` fills the stdlib struct
`struct Tm { int tm_sec; int tm_min; int tm_hour; int tm_mday; int tm_mon; int tm_year; int tm_wday; int tm_yday; int tm_isdst; }`,
with C's field names and meanings (`tm_year` counts from 1900, `tm_mon`
from 0). The time conversions call the system's C library, so they follow
the `TZ` setting as C programs do.

| Function | Result |
| --- | --- |
| `atoi(s)`, `atof(s)` | The number at the start of `s`, or 0, as in C. `atof` reads every form C does (`1e3`, `0x1p4`, `inf`). |
| `strtol(s, base)` | `s` as a number in `base` (2 to 36, or 0 for C's `0x` and `0` prefixes). The whole of `s` must be a number, or it throws. |
| `abs(n)`, `div(a, b)` | Absolute value; quotient and remainder as an `(int, int)`. |
| `rand()`, `srand(seed)` | Numbers from 0 to 32767 from the C standard's sample generator, so a seed gives the same numbers everywhere. A run starts with seed 1. |
| `exit(code)`, `abort()` | End the whole program now with an exit code (`abort` uses 134). No `catch` stops them. |
| `getenv(name)` | An environment variable as a `string?`, or `nil`. |
| `argc()`, `argv()` | The command-line arguments, the program's file first: `spine prog.spn a b` gives 3 and `["prog.spn", "a", "b"]`. |
| `time()`, `clock()` | Seconds since 1970-01-01 UTC; processor time used in millionths of a second. |
| `difftime(end, start)` | The seconds between two times, as a `float`. |
| `localtime(t)`, `mktime(tm)` | Seconds to a `Tm` in the local time zone, and back. `mktime` carries over fields out of range, so day 32 of January is the 1st of February. |
| `strftime(format, tm)` | A time as text, with C's codes: `%Y-%m-%d %H:%M:%S`, `%A`, `%B` and the rest. |

```c
{{#include ../../../examples/system.spn}}
```

## Collections

Picked from Python, on top of the language's `len`, `append`, `has` and
`delete`. Spine has no function values, so there is no `map` or `filter`:
loops do that job, and `sort` takes the place of C's `qsort`. `insert`,
`pop`, `sort` and `reverse` change a list variable (or a field or element)
in place, as `delete` does; the rest return new values.

| Function | Result |
| --- | --- |
| `insert(xs, i, x)` | Puts `x` at position `i` (0 to `len(xs)`), in place. |
| `pop(xs)` | Removes and returns the last element, in place; throws on an empty list. |
| `sort(xs)`, `reverse(xs)` | Sorts or reverses in place. `sort` takes numbers, chars, strings, bools, or tuples of those, compared part by part. |
| `index_of(xs, x)`, `count(xs, x)` | The position of the first `x` as an `int?` (`nil` if none); how many times `x` appears. |
| `slice(xs, start, end)` | The elements from `start` up to, not including, `end`, as Python's `xs[start:end]`: negative positions count from the end. |
| `sum(xs)`, `min(xs)`, `max(xs)` | The total of a list of ints or floats; the smallest and largest element (they throw on an empty list). |
| `range(start, end)` | The ints from `start` up to, not including, `end`. |
| `get(d, key, default)` | The value for `key`, or `default`. |
| `keys(d)`, `values(d)`, `items(d)` | A dict's keys, values or `(key, value)` pairs, in key order. |
| `set_union(a, b)`, `set_inter(a, b)`, `set_diff(a, b)` | Elements in either set, in both, or in `a` but not `b`. |

```c
{{#include ../../../examples/helpers.spn}}
```

## Sync

Go's `sync.WaitGroup` and `sync.Mutex`, written in Spine itself on
channels. Copies of a `WaitGroup` or `Mutex` share the channel inside, so
passing one to spins works as it does in Go. Their fields are internal.

| Function | Result |
| --- | --- |
| `wg_new()`, `wg_add(wg, n)`, `wg_done(wg)`, `wg_wait(wg)` | A wait group; expect `n` more spins; one spin finished; wait until all finished. |
| `mutex_new()`, `lock(m)`, `unlock(m)` | A lock; wait for it and take it; give it back (throws if it is not held). |

```c
{{#include ../../../examples/sync.spn}}
```

## Files and folders

C's `FILE` functions work on a `File` handle that `fopen` makes, and PHP's
functions read and write whole files and folders. Each throws an `Error`
with area `"file"` when the system refuses, so
`string data = file_get_contents(p);` needs no check.

A `File` is a handle: copies refer to the same open file, and a program
cannot look inside one. A variable of type `File` needs a value from
`fopen`, as a channel needs `chan(n)`; write `File?` for one that may be
`nil`. A `File` buffers like C's stdio: reads and writes on one file stay
in order, and output is written out by `fflush`, `fclose`, or when the
program ends. A read or write waits on the disk while holding its worker
thread, which is fine for toy programs.

| Function | Result |
| --- | --- |
| `fopen(path, mode)` | Opens a file: `"r"` to read, `"w"` to write from empty, `"a"` to add at the end, each with an optional `+` to do both. |
| `fclose(f)`, `fflush(f)` | Closes the file, or writes out its buffered output. Using a closed file throws. |
| `fprintf(f, format, ...)`, `fputs(s, f)`, `fputc(c, f)` | Write formatted text, a string or a char, as `printf` does. |
| `fscanf(f, format, &vars...)`, `fgets(f)`, `fgetc(f)` | Read as `scanf` does; read a line with its newline (`nil` at the end); read one char as an `int` (`-1` at the end). |
| `feof(f)` | Whether a read reached the end. |
| `remove(path)`, `rename(from, to)` | Delete a file (or an empty folder); rename or move one. |
| `file_get_contents(path)`, `file_put_contents(path, data)` | A whole file as a string; write one, replacing it (returns the bytes written). |
| `file_exists(path)`, `is_file(path)`, `is_dir(path)`, `filesize(path)` | What is at a path, and a file's size in bytes. |
| `mkdir(path)`, `rmdir(path)`, `scandir(path)` | Make a folder, remove an empty one, and list a folder's names, sorted, without `.` and `..`. |
| `getcwd()`, `chdir(path)` | The current folder, and changing it. |
| `copy(from, to)` | Copies a file. |
| `basename(path)`, `dirname(path)` | The last part of a path, and the rest, as in PHP: `dirname("notes.md")` is `"."`. |

```c
{{#include ../../../examples/files.spn}}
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

## Constants

The stdlib's constants, from C. Like a program's own constants, they
never change.

| Constant | Type | Value |
| --- | --- | --- |
| `EOF` | `int` | `-1`, what `getchar`, `fgetc` and `scanf` give at the end of input. |
| `RAND_MAX` | `int` | `32767`, the largest number `rand` gives. |
| `CLOCKS_PER_SEC` | `int` | `1000000`, the `clock()` units in a second. |
| `M_PI`, `M_E` | `float` | π and e. |
| `stdin`, `stdout`, `stderr` | `File` | The standard streams, for `fgets`, `fscanf`, `fprintf` and the rest. |

```c
{{#include ../../../examples/constants.spn}}
```

## Network

TCP sockets and a small HTTP/1.1 client and server, without TLS (so
`http://` only). Every call that can wait on the network runs on a helper
thread while the calling spin waits, so the other spins keep running. While
such a call is pending, a program that looks stuck is not called a
deadlock: it may be waiting for the next connection.

Listening gives a channel. `tcp_listen` sends each new connection on it as
a `Socket`; `http_listen` sends each request as an `HttpRequest`, and the
program answers by sending an `HttpResponse` on the request's `reply`
channel. Closing the channel stops the listener. Loop over it with
`for (HttpRequest r in requests) { ... }`. Errors throw an `Error` with
area `"net"` or `"http"`; an HTTP status such as `404` is not an error.

```c
struct HttpResponse { int status; dict string string headers; string body; }
struct HttpRequest {
    string method; string path; dict string string headers; string body;
    chan HttpResponse reply;
}
```

| Function | What it does |
| --- | --- |
| `tcp_connect(host, port)` | Connect, and return a `Socket`. |
| `tcp_listen(address)` | Listen on `"127.0.0.1:8080"` (or `":8080"` for every interface), and return a `chan Socket` of new connections. |
| `sock_read(s, max)` | Up to `max` bytes, as soon as some arrive; `""` once the other side has closed. |
| `sock_readline(s)` | The next line with its newline, or `nil` at the end, like `fgets`. |
| `sock_write(s, data)` | Send all of `data`, and return its length. |
| `sock_close(s)` | Close the socket. |
| `http_get(url)` | Fetch `url`, and return the `HttpResponse`. Redirects are not followed. |
| `http_post(url, content_type, body)` | Send `body` with a `POST`. |
| `http_listen(address)` | Serve HTTP on `address`, and return a `chan HttpRequest`. The path keeps its query (`/find?q=x`). |
| `urlencode(s)`, `urldecode(s)` | PHP's: spaces become `+`, and every byte but letters, digits and `-_.` becomes `%XX`. |

Header names in a received request or response are lowercase:
`r.headers["content-type"]`. One connection carries one request; the
server adds `Content-Length`, `Connection: close` and, if the program set
none, `Content-Type: text/plain; charset=utf-8`.

```c
{{#include ../../../examples/net.spn}}
```
