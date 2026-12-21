---
name: spine-language-primer
description: Write, run and debug programs in Spine, the small C-like language in the pi-foundry/spinor repository that runs on the spinor goroutine runtime. Use when asked to write or fix a .spn file, explain Spine syntax or type errors, show spins and channels in Spine, or add an example to examples/.
license: MIT
metadata:
  repository: https://github.com/pi-foundry/spinor
  language-version: "0.1.0"
---

# Writing Spine

Spine is a tiny statically typed language that looks like classic C, with
Go-style functions and Go-style concurrency. A program is one `.spn` file.
`spin f(args);` starts a function as a **spin** (spinor's word for a
goroutine). Spins talk over channels.

It is deliberately small. If a feature is not on this page, Spine does not
have it. Do not invent fixed C arrays, `switch`, `++`, `select`, pointers,
imports, generics or methods.

## Run a program

From the repository root (the Rust version is pinned in `.tool-versions`;
use `asdf install` first):

```sh
cargo run --bin spine -- FILE.spn                # one worker thread per CPU
cargo run --bin spine -- --workers 1 FILE.spn    # one thread: fixed, repeatable order
cargo run --bin spine -- FILE.spn a b            # a and b go to argc() and argv()
```

Exit codes: `0` success, `1` syntax or type error, `2` runtime error,
`3` deadlock, `64` bad command line, or the code the program passed to
`exit`. Compile errors print as
`FILE.spn:LINE:COL: message`; runtime errors as
`FILE.spn: runtime error at LINE:COL: message`.

## A complete program

```c
// Sum squares in a spin and send the result back.
struct Job {
    string name;
    int n;
}

func squares(job Job, out chan int) {
    int total = 0;
    int i = 1;
    while (i <= job.n) {
        total = total + i * i;
        i = i + 1;
    }
    out <- total;
    return;
}

func main() {
    chan int out = chan(0);
    spin squares(Job{name: "first", n: 10}, out);
    print("sum of squares:", <-out);
    return;
}
```

Output: `sum of squares: 385`.

<!-- ANCHOR: language -->
## The language

**Program.** Top level holds only `struct` and `func` definitions, in any
order. There must be `func main()` with no parameters and no result.
Comments are `// ...` and `/* ... */`.

**Names.** Keywords and built-ins are lowercase. Struct names must start
with a capital letter (`Point`). Everything else (functions, variables,
parameters, fields) must start with a lowercase letter or `_`.

**Types.** `int` (64-bit signed), `float` (64-bit), `char` (one Unicode
character), `bool`, `string`, `chan T` (any `T`, including structs and
`chan chan int`), structs, tuples such as `(int, string)`, function types
such as `func(int, string) bool`, and the collections `list T`, `dict K V`
and `set T` (nest them freely: `dict string list int`).

**Numbers, as in C.** An `int` turns into a `float`, and a `char` into an
`int`, wherever C would convert them on its own: `float f = 3;`,
`int i = 'a';`, `x / 2` with a float `x`. Going the other way needs a
cast: `(int) 2.7` (gives `2`, toward zero), `(char) 98`, `(float) n`.
`(int) true` gives `1`, and `(string) x` turns an int, float, char or bool
into text.

**Structs.**

```c
struct Point { int x; int y; }
struct Move { string who; Point to; }    // structs can hold structs
```

A struct cannot contain itself directly (an optional field `Point? next;` is fine). Build one with a literal:
`Point{x: 1, y: 2}`. Fields left out get their zero value. Read and write
fields with `.`: `m.to.x = m.to.x + 1;`.

**Functions.** Go-style: parameters are `name type`, and the result type
comes after the parentheses.

```c
func add(a int, b int) int { return a + b; }
func greet(who string) { print("hi", who); return; }
```

Every path through a function must end in `return` (with a value when the
function has a result type, a bare `return;` when it has none). An
`if` with an `else` counts when both sides return. A `while (true)` or
`for (;;)` loop counts as an ending, unless a `break` leaves it. A function may be called before its definition.
Recursion is fine.

**Function values and closures.** A function type is written
`func(int, string) bool` (`func()` for no parameters and no result). A
`func` literal makes one, Go-style; naming a function makes one too.

```c
int k = 3;
func(int) int times = func (x int) int { return x * k; };
func(int) int sq = square;                  // a named function as a value
print(times(5), sq(4));                     // 15 16
print(make_adder(2)(40), ops["neg"](5));    // calls of any function value
list int big = filter(xs, func (x int) bool { return x > k; });
spin worker(func () string { return "job"; }, out);
```

- A literal **copies** the outer variables it uses when it is made, and can
  only **read** those copies: `k = 4;` inside it is a compile error. Later
  changes outside do not reach it. Declare a variable of its own to change.
- So closures share nothing: passing one to a spin or sending it on a
  `chan func() string` is safe. Channels stay the one thing spins share.
- A literal's body follows the function rules: `return` on every path,
  no `break` out of it. It has no name, so it cannot call itself.
- No zero value (like a channel): `func(int) int f;` needs a value. No
  `==`, no JSON form, not a dict key. Stdlib functions are not values:
  wrap them, `func (x float) float { return sqrt(x); }`.

**Tuples.** Two or more values together: `(int, string) t = (1, "a");`.
Read or set a part with `t.0`, `t.1` (also nested: `n.0.1`). A function
can return a tuple, and one declaration can take it apart:

```c
func divmod(a int, b int) (int, int) { return (a / b, a % b); }
int q, int r = divmod(17, 5);      // every variable needs its type
```

**nil and optional types.** `nil` is a value of its own type. Only an
optional type, written `T?`, can hold it: `int? found = nil;`,
`Node? next;` (zero value `nil`). This is how a struct can point to
another of its kind, as in a linked list:

```c
struct Node { int value; Node? next; }
```

A `T?` must be checked before use. Inside `if (x != nil) { ... }` (or
after `if (x == nil) { return ...; }`) the checker treats `x` as a plain
`T`. A cast `(int) x` also works, and throws an `Error` with area `"nil"`
when `x` is `nil`. A plain `T` fits where a `T?` is wanted. `int??` and
`nil?` are not allowed.

**Exceptions, early C++ style.** `throw` takes a value of any type.
`catch` picks it by its exact type, `catch (...)` takes anything and must
come last, and `throw;` inside a catch throws the same value again. There
is no `finally`.

```c
struct NotFound { string path; }

try {
    open_config("x.conf");
} catch (NotFound e) {
    print("not found:", e.path);
} catch (Error e) {                // runtime errors: area "runtime"
    print(e.area, e.msg);
} catch (...) {
    throw;                         // pass anything else on
}
```

`Error` is built in: `struct Error { string area; string msg; }`. Runtime
errors such as division by zero arrive as an `Error` with area
`"runtime"`, so a program can catch them. A value nobody catches ends the
program with a runtime error (exit code 2). Each spin has its own stack
of `try` blocks: an exception never crosses into another spin. A `throw`
counts as an ending for the "every path must return" rule, and so does a
`try` whose body and catches all end.

**Collections.** Lists, dicts and sets are values like everything else.

```c
list int xs = [3, 1, 2];
xs = append(xs, 5);              // append gives a new list; assign it back
xs[0] = 30;                      // indexes start at 0
print(xs[1], len(xs), has(xs, 5), xs + [7, 8]);

dict string int counts = {};     // or {"a": 1, "b": 2}
counts["to"] = counts["to"] + 1; // a missing key reads as the zero value
delete(counts, "to");            // also delete(s, x) and delete(xs, i)

set string seen = {"b", "a"};    // {} is an empty dict, or set where one is wanted
seen = append(seen, "c");        // adding a value twice keeps one
list Point path = [Point{x: 0, y: 0}];
path[0].y = 20;                  // assign into elements and their fields
```

- Dict keys and set elements are ints, chars, bools, strings, or tuples
  and structs of those. Both come out in **sorted order**, so output is
  always the same.
- `[]` and `{}` need a declared type to fill (`print([])` is an error).
  A non-empty literal takes its type from its first item.
- Indexing past the end of a list, or a negative index, is a runtime
  error. A string can be indexed (`s[0]` is a `char`) but not changed in
  place. Sets have no index; use `has` or a loop.
- A list can hold its own struct type, so trees work:
  `struct Tree { int v; list Tree kids; }`.
- Copies are cheap: storage is shared until one copy changes. A list
  passed to a function or sent to a spin is still that function's own copy.

**Loops over collections.** `for (T x in c) { ... }` runs over a list's
elements, a set's elements, a dict's keys (sorted) or a string's chars.
The variable's type must be the element type. The collection is read once
at the start, so changing it inside the loop does not change the loop.
`break` and `continue` work as usual. Over a channel, the loop receives
until the channel is closed and empty (Go's `for v := range c`); it is the
way to read a channel of a type with no zero value, such as `chan Socket`.

```c
for (string w in counts) { print(w, counts[w]); }
for (char c in "spine") { print(c); }
for (int v in results) { total = total + v; }   // until close(results)
```

**Variables.** C-style declarations, inside a function:

```c
int n = 3;
string s;              // zero value: ""
Point p;               // zero value: Point{x: 0, y: 0}
chan int c = chan(4);  // channels have no zero value: always give one
```

Zero values: `0`, `0.0`, `'\0'`, `false`, `""`, `nil` for a `T?`, empty collections, and structs of zeros. A struct with a
`chan` field has no zero value either, so it needs a literal that sets the
channel. A name cannot be declared twice in the same block; an inner block
may reuse it.

**Constants.** A name of two or more characters in capitals, with no
lowercase letter (`MAX`, `M_PI`), is a constant: it can never change, as
in C's `#define` names. The only top-level declarations are constants,
with a value: `int SIZE = 8;`. They are worked out in order before `main`
runs (one may use those before it), and every function and spin reads
them. There are no shared variables: spins share only channels. A local
`int LIMIT = 3;` is a constant too. Struct names keep a lowercase letter
(`Point`, `NotFound`), so `struct HTTP` is an error. The stdlib adds `EOF`,
`RAND_MAX`, `CLOCKS_PER_SEC`, `M_PI`, `M_E`, and the Files `stdin`,
`stdout` and `stderr`.

**Everything is mutable and everything is a value.** Assignment, passing
an argument, `spin` arguments and channel sends all **copy**. Changing a
copy never changes the original. The only shared thing is a channel: a
copy of a channel value is the same channel.

**Statements.**

```c
x = expr;                    // assign to a variable or field
if (cond) { ... } else if (cond) { ... } else { ... }
while (cond) { ... }
for (int i = 0; i < n; i = i + 1) { ... }   // C-style; any part may be empty
break; / continue;           // inside a loop; continue runs the step
return; / return expr;
{ ... }                      // nested block
spin f(args);                // start f as a spin
yield;                       // let other spins run
c <- v;                      // send
f(args);                     // call, result ignored
```

Braces are required after `if`, `else`, `while` and `for`. A variable
declared in a `for` header belongs to the loop. There is no `++`: write
`i = i + 1`. Conditions must be
`bool` (no integers as conditions).

**Expressions**, lowest precedence first, as in C: `||`, `&&`, `|`, `^`,
`&`, `== !=`, `< <= > >=`, `<< >>`, `+ -`, `* / %`, then unary
`! - ~ <-` and casts `(int) x`, then field access `.`. `&&` and `||`
short-circuit.

- `+ - * /` work on numbers; an int next to a float makes a float, so
  `7 / 2` is `3` and `7 / 2.0` is `3.5`. `+` also joins two strings.
- `%`, `& | ^ ~ << >>` need ints (or chars, used as ints).
- `<` and friends compare numbers, or two chars.
- `==` and `!=` compare two values of the same type, including strings
  and structs; an int and a float compare as floats.
- Floats follow IEEE 754 like C: `1.0 / 0.0` prints `inf`.
- Literals: `42`, `1_000`, `0xFF`, `3.25`, `1e-3`, `'a'`, `true`,
  `false`, `"text"`. Escapes in strings and chars: `\n \t \r \0 \\ \" \'`.
- `$"..."` strings fill in expressions, as in C#: `$"Hi {name}, {n + 1}"`.
  `{x,8}` right-aligns to 8 characters and `{x,-8}` left-aligns.
  `{x:F2}` adds a format: `F2` fixed decimals, `E3` scientific, `G`
  general, `N2` with thousands commas (numbers), `D5` leading zeros, `X`
  and `x` hexadecimal (ints only); `{x,8:F2}` does both. `{{` and `}}` write
  one brace. A hole with no format shows the value as `print` does. A
  plain `"..."` string never changes, so `"{"` is a brace.
- `print` shows floats always with a dot or an exponent: `2.0`, `0.1`,
  `1e300`.

## Built-in functions

| Call | Type | Meaning |
| --- | --- | --- |
| `print(a, b, ...)` | none | Print the values separated by spaces, then a newline. Structs print as `Point{x: 1, y: 2}`, strings inside structs in quotes. |
| `sleep(ms)` | none | Pause this spin for `ms` milliseconds. Other spins keep running. |
| `chan(n)` | `chan T` | A channel with a buffer of `n` (`0` = unbuffered). `T` comes from the context, so write `chan int c = chan(0);`, pass it straight to a `chan T` parameter, or assign it to a `chan T` variable. |
| `close(c)` | none | No more values will be sent on `c`. |
| `recv(c, v)` | `bool` | Receive into the variable or field `v`. Returns `false`, leaving `v` unchanged, once `c` is closed and empty. |
| `len(x)` | `int` | Length of a string (in chars), list, dict or set, or the number of values waiting in a channel's buffer. |
| `append(c, x)` | `list T` / `set T` | The list with `x` added at the end, or the set with `x` added. Write `xs = append(xs, x);`, which grows `xs` in place. |
| `has(c, x)` | `bool` | Whether a list or set holds `x`, a dict has the key `x`, or a string contains the string `x`. |
| `delete(c, k)` | none | Remove a dict key, a set element, or a list element by index, in place. `c` must be a variable, field or element. |

`<-c` is the receive expression. On a closed, empty channel it gives the
zero value of the element type, as in Go. Use `recv(c, v)` when you need
to know that the channel is closed.

You cannot define a function named like a built-in.

## Standard library

The `spine` command always loads the standard library, so its functions
are in scope with no import. Their names are reserved like the built-ins.
A failing function throws `Error { string area; string msg; }`.

- **Input and output:** `printf(format, ...)`, `sprintf(format, ...)` (returns a
  `string`), `scanf(format, &a, &b)`, `sscanf(s, format, &a)`, `getchar()`
  (`-1` at the end of input), `putchar(c)`, `puts(s)`. Formats follow C.
  With a literal format, a wrong count or type is a compile error. `scanf`
  and `sscanf` store into variables (`&` in front is optional, as in C
  lines), and return how many values
  they stored (`-1` if the input ended first), so loop with
  `while (scanf("%d", &n) == 1) { ... }`.
- **Strings:** `strlen strcmp strncmp strcat`, `strchr strrchr strstr`
  (a position as `int?`, `nil` if not found), `toupper tolower` (a char or
  a whole string), `isdigit isalpha isalnum isspace isupper islower`, and
  from PHP `substr(s, start, length)` (negative counts from the end),
  `str_replace(search, with, s)`, `str_repeat`, `str_pad(s, width, pad)`
  (negative width pads on the left), `trim`, `explode(sep, s)` and
  `implode(sep, parts)`. Positions count characters from 0. Every function
  returns a new string.
- **System and time:** `atoi atof strtol(s, base) abs div(a, b)` (`div`
  returns `(int, int)`), `rand srand` (0 to 32767, seed 1 by default),
  `exit(code)` and `abort()` (end the whole program; no `catch` stops
  them), `getenv(name)` (`string?`), `argc() argv()` (the program's name
  first), `time() clock() difftime(end, start)`, and
  `localtime(t) mktime(tm) strftime(format, tm)` with the stdlib
  `struct Tm { int tm_sec; ... int tm_isdst; }`, C's fields.
- **Collections:** `insert(xs, i, x) pop(xs) sort(xs) reverse(xs)` change
  a list variable in place (pass the variable, a field or an element);
  `index_of count slice(xs, start, end) sum min max range(start, end)`,
  `get(d, key, default) keys values items` (key order), and
  `set_union set_inter set_diff` return new values. With function values:
  `map(xs, f) filter(xs, keep) reduce(xs, init, f) any(xs, test)
  all(xs, test)` return new values, and `sort_by(xs, less)` sorts in place
  (stable) with `less(a, b)`.
- **Sync:** `WaitGroup wg = wg_new(); wg_add(wg, 1); wg_done(wg);
  wg_wait(wg);` and `Mutex m = mutex_new(); lock(m); unlock(m);`, as in Go.
  Copies share the same group or lock, so pass them to spins.
- **Files and folders:** `File f = fopen(path, "r");` (`"w"`, `"a"`, with an
  optional `+`), then `fprintf(f, ...) fscanf(f, ...) fputs(s, f)
  fputc(c, f) fgets(f)` (a `string?` line with its newline, `nil` at the
  end) `fgetc(f) feof(f) fflush(f) fclose(f)`. A `File` is a handle: it has
  no zero value (write `File?` for maybe-nil) and copies share the file.
  Whole files and folders: `file_get_contents file_put_contents
  file_exists is_file is_dir filesize mkdir rmdir scandir getcwd chdir
  copy remove rename basename dirname`. Failures throw an `Error` with
  area `"file"`.
- **Math:** `sqrt pow exp log log10 sin cos tan asin acos atan atan2 floor
  ceil round fabs fmod hypot`, on floats (ints convert on their own).
- **TCP:** `Socket s = tcp_connect(host, port);`,
  `chan Socket conns = tcp_listen("127.0.0.1:9000");` (`":9000"` = every
  interface; close the channel to stop), `sock_read(s, max)` (what has
  arrived, `""` at the end), `sock_readline(s)` (`string?` with its
  newline), `sock_write(s, data)`, `sock_timeout(s, ms)` (a deadline per
  call; throws "timed out"), `sock_close(s)`. Errors: area `"net"`.
- **HTTP server:** `HttpServer s = http_server(":8080");` (`"127.0.0.1:0"`
  = any free port, then `http_address(s)`), `http_route(s, "GET",
  "/users/{id}")` (methods `GET POST PUT PATCH DELETE HEAD OPTIONS`, `"*"`,
  or `"WS"` for WebSockets; `{*rest}` takes the rest of the path),
  `http_static(s, "/static", folder)`, `http_limits(s, max_body,
  timeout_ms)`, `http_tls(s, cert_pem, key_pem)`, then
  `chan HttpRequest reqs = http_start(s);` and
  `for (HttpRequest r in reqs) { respond(r, resp_text(200, "hi")); }`.
  `HttpRequest` has `method path route params query headers cookies form
  body remote websocket` (dicts of strings; header names lowercase;
  `route` is the pattern that matched). Build answers with `resp_text
  resp_html resp_json(status, x) resp_bytes resp_redirect(url)`, and
  `set_cookie(resp, name, value, "Path=/; HttpOnly")`. `respond` returns
  false when the request already timed out. Unmatched paths get 404, wrong
  methods 405, big bodies 413 without reaching the program.
  `http_stop(s, grace_ms)` finishes requests in progress, then closes the
  channel. Wrap handler code in `try`/`catch` and answer errors: an
  uncaught error in any spin ends the program.
- **HTTP client:** `HttpResponse r = http_get(url);`,
  `http_post(url, content_type, body)`, `http_request(method, url,
  headers, body, timeout_ms)`; `http` and `https`; a 404 is a response,
  not an error; redirects are not followed. Errors: area `"http"`.
- **JSON:** `json_encode(x)`, `json_pretty(x)`, `json_valid(s)`, and
  `Person p = json_decode(s);` (the type comes from where the value goes;
  missing fields get zero values; `null` only for `T?`). Errors name the
  place: `$.items[2].price: expected a float, found a string`.
- **Templates (Jinja syntax, MiniJinja):** `template_dir(folder)`, then
  `render("page.html", data)` or `render_string(src, data)`; `data` is a
  struct or dict. `.html` files and `render_string` escape HTML; `|safe`
  for trusted HTML. `{% extends %}`, `{% block %}`, `{% include %}`,
  `{% for x in xs %}`, `{% if %}`, filters `upper lower title length
  default join round urlencode tojson`.
- **WebSockets:** on a `"WS"` route, `WebSocket ws = ws_accept(r);`, then
  `for (WsMessage m in ws_messages(ws)) { ... }` (`m.text`, `m.bytes`,
  `m.binary`; ends when the socket closes), `ws_send(ws, text)` and
  `ws_send_bytes(ws, list int)` (false when closed, or when the client
  fell 64 messages behind and was cut off), `ws_close(ws)`, `ws_id(ws)` (a
  key for a dict of members). `ws_connect("ws://...")` is a client.
  Keep shared state (rooms, members) in one hub spin fed by a channel.
- **Logging:** `log_info(msg, {"key": "value"})`, `log_debug`, `log_warn`,
  `log_error` (JSON lines on stderr), `log_level("warn")`,
  `log_file(path, max_bytes, keep)` (append, rotate to `path.1`...).
- **Time (milliseconds, any zone):** `time_ms()`, `rfc3339(ms, zone)`,
  `rfc3339_parse(s)`, `time_format(ms, fmt, zone)`, `time_parse(s, fmt,
  zone)`, `time_offset(ms, zone)`, `time_add(ms, n, unit, zone)`,
  `time_diff(from, to, unit, zone)` (units `ms s min h day week month
  year`), `duration_text(ms)`, `local_zone()`. Zones are IANA names,
  `"UTC"` or `"local"`. The C functions (`time`, `localtime`) count seconds.
- **URLs, base64, hashes:** `Url u = url_parse(s);` (`scheme user password
  host port path query fragment params`), `url_join(base, ref)`,
  `urlencode urldecode`, `base64_encode base64_decode`
  (`_bytes` versions for `list int`), `md5(s)`, `sha256(s)` (hex).
- **Statistics:** `mean median variance stddev` and `percentile(xs, p)` on
  a `list int` or `list float` (float result; empty lists throw),
  `gcd(a, b)`, `lcm(a, b)`.
- **Other programs:** `ProcessResult r = run(prog, args, input,
  timeout_ms);` (`code out err timed_out`; no shell, so arguments stay
  literal; timeout gives code -1). `system(cmd)` runs `/bin/sh -c cmd` and
  returns the exit code; never build `cmd` from user text.
- **Gotcha:** arguments of `spin f(<-c)` are read before the spin starts,
  so that `<-c` waits in the caller.


## Concurrency rules

- `spin f(a, b);` evaluates and copies `a` and `b` in the current spin,
  then starts `f` on its own stack. Any function can be spun, also one
  with a result (the result is dropped) and built-ins such as
  `spin print("hi");`. `recv` cannot be spun.
- **The program ends when every spin has finished**, not when `main`
  returns. (Go is different: it exits when `main` returns.)
- An unbuffered send waits for a receiver; a buffered one waits only when
  the buffer is full.
- Sending on a closed channel and closing a channel twice are runtime
  errors (exit code `2`).
- **Deadlock**: if every spin is waiting and nothing can wake one, the run
  stops with `all spins are asleep - deadlock!` (exit code `3`). The usual
  causes: a receive with no sender left, an unbuffered send nobody
  receives, or a `while (recv(c, v))` loop on a channel nobody closes.
- Spins run on several threads. With more than one worker, the order of
  output between spins is not fixed. Use `--workers 1` when you need the
  same output every time (for tests and examples), or make the order
  explicit with channels.
- Long loops are fine: Spine lets other spins run at the end of each
  `while` or `for` iteration once a spin has used about 10 ms.

## Runtime errors

Exit code `2` with a position: `division by zero` (ints only),
`integer overflow`, a shift by less than 0 or more than 63, a cast that
does not fit (`(int) 1e30`, `(char) -1`),
`send on closed channel`, a second `close`, `sleep` or `chan` with a
negative number, and `stack overflow in a call to `f`` (each spin has an
8 MiB stack; deep recursion stops cleanly before it runs out).

<!-- ANCHOR_END: language -->

## Checklist before you hand over a program

1. `func main() { ...; return; }` exists and takes nothing.
2. Every function ends in `return` on every path.
3. Struct names are capitalized; nothing else is.
4. Every `chan T` variable is initialized with `chan(n)` or a channel value.
5. Every `while (recv(c, v))` loop has a sender that calls `close(c)`.
6. Every value a spin sends is received by someone, or fits in the buffer.
7. Run it with `--workers 1` and with the default workers.

## More

- [references/patterns.md](references/patterns.md): tested idioms
  (wait for N spins, fan-in, pipelines, a done channel, worker pools,
  request and reply).
- [references/errors.md](references/errors.md): common compile errors and
  what fixes them.
- `examples/*.spn` in the repository: runnable programs.
- `crates/spine/src/parser.rs` has the full grammar at the top.
