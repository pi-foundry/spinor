# time_diff

**time_diff** — Whole units between two times

## Description

```c
func time_diff(from int, to int, unit string, zone string) int
```

Counts whole units from `from` to `to`, rounding toward zero. Days and longer count in `zone`'s calendar.

## Parameters

- `from`: The start, in milliseconds since 1970.
- `to`: The end, in milliseconds since 1970.
- `unit`: `ms`, `s`, `min`, `h`, `day`, `week`, `month` or `year`.
- `zone`: The zone whose calendar counts days and longer.

## Return values

The number of whole units; negative if `to` is earlier.

## Errors

Throws an `Error` with area `"time"` for an unknown unit or zone.

## Examples

**Example #1: Days until Christmas**

```c
int today = rfc3339_parse("2026-01-01T00:00:00Z");
int christmas = rfc3339_parse("2026-12-25T00:00:00Z");
print(time_diff(today, christmas, "day", "UTC"));
print(time_diff(today, christmas, "month", "UTC"));
```

The above example will output:

```text
358
11
```

---

Part of [Time zones and RFC 3339](../time.md).
