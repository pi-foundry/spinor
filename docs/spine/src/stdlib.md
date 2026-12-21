# The standard library

Spine's standard library follows the C standard library first, with a few
picks from PHP and Python where C has nothing. Each area keeps to about 20
functions. Every function is always in scope: there is no module system
and nothing to import. A program cannot define a function or struct with
a stdlib name.

This chapter is a tour. The [API reference](api/index.md) has a page for
every function, with its parameters, errors and tested examples.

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
`delete`. `sort` takes the place of C's `qsort`. `insert`, `pop`, `sort`,
`sort_by` and `reverse` change a list variable (or a field or element) in
place, as `delete` does; the rest return new values. The last six take a
function value, usually a `func` literal.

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
| `map(xs, f)`, `filter(xs, keep)` | `f` applied to each element; the elements for which `keep` gives `true`. |
| `reduce(xs, init, f)` | Folds the list: `f(f(init, xs[0]), xs[1])` and so on. |
| `any(xs, test)`, `all(xs, test)` | Whether `test` gives `true` for some element, or for every one. |
| `sort_by(xs, less)` | Sorts in place by `less(a, b)` (is `a` before `b`?); stable, so equal elements keep their order. |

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

## Time zones and RFC 3339

C's `time`, `localtime`, `mktime`, `difftime` and `strftime` (above) count
seconds in the machine's zone. These count **milliseconds** since 1970
and take any [IANA time zone](https://en.wikipedia.org/wiki/List_of_tz_database_time_zones)
by name (`"America/Lima"`, `"Europe/Madrid"`), `"UTC"`, or `"local"`. They
use the [jiff](https://crates.io/crates/jiff) crate and the system's time
zone database. Errors throw an `Error` with area `"time"`.

| Function | What it does |
| --- | --- |
| `time_ms()` | Now, in milliseconds since 1970 (`time_ms() / 1000` is `time()`). |
| `rfc3339(ms, zone)` | `2026-12-20T18:14:41.512-05:00`; `Z` in UTC. Milliseconds appear only when there are some. |
| `rfc3339_parse(s)` | The milliseconds of an RFC 3339 text, with `Z` or an offset. |
| `time_format(ms, format, zone)` | `strftime` in a zone; also `%f` (fractions, `%3f` for milliseconds), `%z` (`-0500`), `%:z` (`-05:00`), `%Z` (`CET`), `%Q` (`Europe/Madrid`). |
| `time_parse(s, format, zone)` | The reverse; a text with no offset of its own is read in `zone`. |
| `time_offset(ms, zone)` | Seconds east of UTC there and then: `-18000` in Lima. |
| `time_add(ms, n, unit, zone)` | `n` units later (earlier if negative). Units: `ms`, `s`, `min`, `h`, `day`, `week`, `month`, `year`. Days and longer follow the calendar in `zone`: a day across a clock change keeps the time of day, and a month after January 31 is February 28. |
| `time_diff(from, to, unit, zone)` | Whole units from `from` to `to`, toward zero; negative if `to` is earlier. Days and longer count in `zone`'s calendar. |
| `duration_text(ms)` | `1h 2m 3s 500ms`, for logs and pages (hours, not days, since days vary in length). |
| `local_zone()` | The machine's zone: `America/Lima`. |

## URLs, base64 and hashes

From the [url](https://crates.io/crates/url),
[percent-encoding](https://crates.io/crates/percent-encoding),
[base64](https://crates.io/crates/base64), [md-5](https://crates.io/crates/md-5)
and [sha2](https://crates.io/crates/sha2) crates.

```c
struct Url { string scheme; string user; string password; string host; int port;
             string path; string query; string fragment; dict string string params; }
```

| Function | What it does |
| --- | --- |
| `url_parse(s)` | A `Url` (WHATWG rules, as browsers parse). `port` is the one written or the scheme's usual one (80, 443), else 0; `params` is the query decoded. Throws area `"url"`. |
| `url_join(base, ref)` | `ref` read relative to `base`, as a browser follows a link. |
| `urlencode(s)`, `urldecode(s)` | PHP's: a space is `+`, other bytes but letters, digits and `-_.` are `%XX`. |
| `base64_encode(s)`, `base64_decode(s)` | Standard base64. Decoding also takes the URL-safe alphabet, missing padding and line breaks; it throws if the bytes are not UTF-8 text. |
| `base64_encode_bytes(bytes)`, `base64_decode_bytes(s)` | The same for binary data, as a `list int`. |
| `md5(s)`, `sha256(s)` | The hash of the string's UTF-8 bytes, in lowercase hex. MD5 is for checksums and old protocols only, never for passwords. |

## Statistics

From the [statrs](https://crates.io/crates/statrs) and
[num-integer](https://crates.io/crates/num-integer) crates. The list
functions take a `list int` or a `list float`, return a `float`, and throw
an `Error` with area `"math"` for an empty list rather than give NaN.

| Function | What it does |
| --- | --- |
| `mean(xs)`, `median(xs)` | The average, and the middle value (the mean of the two middle ones for an even count). |
| `variance(xs)`, `stddev(xs)` | The sample variance and standard deviation (divided by n - 1, as Python's `statistics.variance`); at least 2 numbers. |
| `percentile(xs, p)` | The value below which `p` percent of the data falls, `p` from 0 to 100, between data points by method R-8 of Hyndman and Fan. |
| `gcd(a, b)`, `lcm(a, b)` | Greatest common divisor and least common multiple, always 0 or more. |

```c
{{#include ../../../examples/toolbox.spn}}
```

## Running programs

Two functions start other programs, using tokio's process support.

```c
struct ProcessResult { int code; string out; string err; bool timed_out; }
```

| Function | What it does |
| --- | --- |
| `run(program, args, input, timeout_ms)` | Run `program` with the arguments in `args` (a `list string`) and wait for it. No shell is involved, so spaces, `$`, `;` or `*` in an argument reach the program as they are. `input` is written to its standard input (`""` for none). It returns a `ProcessResult` with the exit code and everything the program wrote to standard output and standard error. With a `timeout_ms` above 0, a program still running after that many milliseconds is killed, and the result has `code` -1 and `timed_out` true. A program that cannot start throws an `Error` with area `"process"`. |
| `system(command)` | Run `command` through `/bin/sh -c`, as C's `system()` does, with the program's own input and output, and return its exit code. Shell syntax works here, so never build the command from text a user typed. |

The spin waits; other spins keep running. `run` is the safe choice for
anything with outside data in it:

```c
ProcessResult r = run("git", ["log", "-1", "--format=%s"], "", 5000);
if (r.code == 0) {
    print($"last commit: {trim(r.out)}");
} else {
    print($"git failed ({r.code}): {r.err}");
}

r = run("sort", [], "pear\napple\nfig\n", 0);   // feed standard input
print(r.out);                                       // apple, fig, pear

int status = system("ls -l | wc -l");              // pipes need the shell
```

## Network, JSON, templates and logging

The functions for web applications have a page of their own,
[Web applications](web.md): TCP sockets (`tcp_connect`, `tcp_listen`,
`sock_read`, `sock_readline`, `sock_write`, `sock_timeout`,
`sock_close`), the HTTP server (`http_server`, `http_route`, `http_static`,
`http_limits`, `http_tls`, `http_start`, `http_address`, `http_stop`,
`http_listen`, `respond`, and the `resp_` builders and `set_cookie`), the
HTTP client (`http_get`, `http_post`, `http_request`), WebSockets (`ws_`),
JSON (`json_encode`, `json_pretty`, `json_decode`, `json_valid`) and
templates (`template_dir`, `render`, `render_string`).

```c
{{#include ../../../examples/net.spn}}
```
