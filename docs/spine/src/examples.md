# Examples

Every program in the repository's
[`examples/`](https://github.com/pi-foundry/spinor/tree/wip/examples)
folder runs in the test suite, and its whole output is compared with a
saved copy next to it.

| Program | Shows |
| --- | --- |
| `pingpong.spn` | Two spins pass a counter back and forth over unbuffered channels. |
| `interleave.spn` | Spins taking turns with `yield`. |
| `busy.spn` | Time slices: spins that never yield still share a worker. |
| `sleepsort.spn` | Sleeping spins woken in order by the timer heap. |
| `many.spn` | Ten thousand spins alive at the same time. |
| `deadlock.spn` | Every spin waits: the run stops with a deadlock error. |
| `structs.spn` | Structs copied over a channel. |
| `pipeline.spn` | A pipeline of spins, closed from the front. |
| `parallel.spn` | CPU-bound spins on all workers. |
| `loops.spn` | C's `for`, `break` and `continue`. |
| `numbers.spn` | `float`, `char`, casts and bitwise operators. |
| `tuples.spn` | Tuples and functions with several results. |
| `exceptions.spn` | `try`, `catch` by type, `catch (...)` and `throw;`. |
| `nil.spn` | Optional types, `nil` and a linked list. |
| `collections.spn` | Lists, dicts, sets and `for (... in ...)`. |
| `math.spn` | The math functions of the standard library. |
| `stdio.spn` | C's `printf` and `scanf`, reading `stdio.in`. |
| `strings.spn` | String and character functions, and `$"..."` strings. |
| `system.spn` | Numbers from text, `rand`, the command line and times. |
| `helpers.spn` | The list, dict and set helpers. |
| `sync.spn` | `WaitGroup` and `Mutex`. |
| `constants.spn` | Top-level constants, local ones, and the stdlib's (`EOF`, `M_PI`, `stdout`). |
| `files.spn` | Files and folders: `fopen`, `fprintf`, `fscanf`, `fgets` and PHP's file functions. |
| `toolbox.spn` | Time zones, RFC 3339, calendar arithmetic, URLs, base64, hashes and statistics. |
| `closures.spn` | Function values and closures: `func` literals, `map`, `filter`, `reduce`, `sort_by`, and jobs sent to a spin through a channel. |
| `net.spn` | A TCP echo server and its client, and a read deadline. |

## Web applications

Each one serves on port 8080 when run as it is, and runs a scripted test
of itself with `--check` (that is what the test suite runs). See
[Web applications](web.md).

| Program | Shows |
| --- | --- |
| `web/echo/echo.spn` | A JSON API: routes with parameters, query strings, forms, cookies, body limits and errors as JSON. |
| `web/guestbook/guestbook.spn` | Server-rendered pages with templates (inheritance, includes), a form, a redirect and static files. |
| `web/chat/chat.spn` | A chat with rooms over WebSockets: one hub spin, one spin per browser, broadcast and leaving. |
| `web/jobs/jobs.spn` | Background jobs in spins, with their progress streamed to every open dashboard. |
| `web/guestbook-sqlite/` | The guestbook on SQLite, through a custom Rust host: see [Extending Spine from Rust](extending.md). |

## Classics

The [`examples/classics/`](https://github.com/pi-foundry/spinor/tree/wip/examples/classics)
folder holds textbook problems with their history in the comments: the
dining philosophers, producers and consumers, the sleeping barber,
readers and writers, the cigarette smokers, Hoare's prime sieve, Euclid,
Eratosthenes, the Towers of Hanoi, quicksort and Conway's Game of Life.

```c
{{#include ../../../examples/classics/dining_philosophers.spn}}
```

