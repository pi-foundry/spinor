# System and time

From C's `<stdlib.h>` and `<time.h>`. Times here are Unix seconds in an
`int`, and the conversions use the machine's time zone (the `TZ`
setting), as C programs do. For milliseconds, RFC 3339 and named time
zones, see [Time zones and RFC 3339](time.md).

Constants: `RAND_MAX` (32767) is the largest number `rand` gives, and
`CLOCKS_PER_SEC` (1000000) is the number of `clock()` units in a second.

## Types

### Tm

```c
struct Tm {
    int tm_sec;
    int tm_min;
    int tm_hour;
    int tm_mday;
    int tm_mon;
    int tm_year;
    int tm_wday;
    int tm_yday;
    int tm_isdst;
}
```

A broken-down time, with C's field names and meanings: `tm_year` counts
from 1900, `tm_mon` from 0 (January), `tm_wday` from 0 (Sunday), and
`tm_yday` from 0 (January 1st). `tm_isdst` is above 0 during summer time.

## Functions

| Function | Description |
| --- | --- |
| [atoi](system/atoi.md) | Read the integer at the start of a string |
| [atof](system/atof.md) | Read the float at the start of a string |
| [strtol](system/strtol.md) | Read a whole string as an integer in a base |
| [abs](system/abs.md) | Absolute value of an int |
| [div](system/div.md) | Quotient and remainder together |
| [rand](system/rand.md) | A pseudo-random number |
| [srand](system/srand.md) | Seed the random numbers |
| [exit](system/exit.md) | End the program with an exit code |
| [abort](system/abort.md) | End the program at once |
| [getenv](system/getenv.md) | Read an environment variable |
| [argc](system/argc.md) | How many command-line arguments there are |
| [argv](system/argv.md) | The command-line arguments |
| [time](system/time.md) | Now, in seconds since 1970 |
| [clock](system/clock.md) | Processor time used |
| [difftime](system/difftime.md) | Seconds between two times |
| [localtime](system/localtime.md) | Unix seconds to a Tm in the local time zone |
| [mktime](system/mktime.md) | A Tm in the local time zone back to Unix seconds |
| [strftime](system/strftime.md) | A Tm as text |
