# Time zones and RFC 3339

C's `time`, `localtime`, `mktime`, `difftime` and `strftime` (see
[System and time](system.md)) count seconds in the machine's zone. These
functions count **milliseconds** since 1970 and take any
[IANA time zone](https://en.wikipedia.org/wiki/List_of_tz_database_time_zones)
by name (`"America/Lima"`, `"Europe/Madrid"`), `"UTC"`, or `"local"` for the
machine's zone. They use the [jiff](https://crates.io/crates/jiff) crate
and the system's time zone database. Errors throw an `Error` with area
`"time"`.

Units for `time_add` and `time_diff`: `ms`, `s`, `min`, `h`, `day`, `week`,
`month`, `year`. Days and longer follow the calendar in the given zone.

## Functions

| Function | Description |
| --- | --- |
| [time_ms](time/time_ms.md) | Now, in milliseconds since 1970 |
| [rfc3339](time/rfc3339.md) | A time as RFC 3339 text in a zone |
| [rfc3339_parse](time/rfc3339_parse.md) | Read RFC 3339 text |
| [time_format](time/time_format.md) | A time as text, in a zone, with strftime codes |
| [time_parse](time/time_parse.md) | Read a time with strftime codes |
| [time_offset](time/time_offset.md) | A zone's offset from UTC at a moment |
| [time_add](time/time_add.md) | A time some units later or earlier |
| [time_diff](time/time_diff.md) | Whole units between two times |
| [duration_text](time/duration_text.md) | A length of time as short text |
| [local_zone](time/local_zone.md) | The machine's time zone |
