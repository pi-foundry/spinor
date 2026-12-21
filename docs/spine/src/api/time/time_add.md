# time_add

**time_add** — A time some units later or earlier

## Description

```c
func time_add(ms int, n int, unit string, zone string) int
```

Adds `n` units to a time. Days and longer follow the calendar in `zone`:
a day across a change to summer time keeps the time of day (so it can be
23 or 25 hours), and a month after January 31 is February 28.

## Parameters

- `ms`: The time, in milliseconds since 1970.
- `n`: How many units; negative for earlier.
- `unit`: `ms`, `s`, `min`, `h`, `day`, `week`, `month` or `year`.
- `zone`: The zone whose calendar counts days and longer.

## Return values

The new time, in milliseconds since 1970.

## Errors

Throws an `Error` with area `"time"` for an unknown unit or zone.

## Examples

**Example #1: A day is not always 24 hours**

```c
int t = rfc3339_parse("2026-03-07T12:00:00-05:00");
print(rfc3339(time_add(t, 1, "day", "America/New_York"), "America/New_York"));
print(rfc3339(time_add(t, 24, "h", "America/New_York"), "America/New_York"));
int end = rfc3339_parse("2026-01-31T10:00:00Z");
print(rfc3339(time_add(end, 1, "month", "UTC"), "UTC"));
```

The above example will output:

```text
2026-03-08T12:00:00-04:00
2026-03-08T13:00:00-04:00
2026-02-28T10:00:00Z
```

---

Part of [Time zones and RFC 3339](../time.md).
