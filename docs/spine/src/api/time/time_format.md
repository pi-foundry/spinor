# time_format

**time_format** — A time as text, in a zone, with strftime codes

## Description

```c
func time_format(ms int, format string, zone string) string
```

Works as `strftime` does, for any zone. Besides C's codes it knows `%f`
(fractions of a second; `%3f` for milliseconds), `%z` (`-0500`), `%:z`
(`-05:00`), `%Z` (an abbreviation such as `CET`) and `%Q` (the zone's
name, such as `Europe/Madrid`).

## Parameters

- `ms`: The time, in milliseconds since 1970.
- `format`: The text, with `%` codes.
- `zone`: An IANA zone name, `"UTC"` or `"local"`.

## Return values

The formatted text.

## Errors

Throws an `Error` with area `"time"` for an unknown zone or code.

## Examples

**Example #1**

```c
int t = rfc3339_parse("2026-12-20T23:14:41.512Z");
print(time_format(t, "%Y-%m-%d %H:%M:%S.%3f %Z", "Europe/Madrid"));
print(time_format(t, "%A %H:%M %:z (%Q)", "Asia/Kolkata"));
```

The above example will output:

```text
2026-12-21 00:14:41.512 CET
Monday 04:44 +05:30 (Asia/Kolkata)
```

---

Part of [Time zones and RFC 3339](../time.md).
