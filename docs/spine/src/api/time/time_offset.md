# time_offset

**time_offset** — A zone's offset from UTC at a moment

## Description

```c
func time_offset(ms int, zone string) int
```

The offset can change during the year where clocks move for summer time, so it needs the moment as well as the zone.

## Parameters

- `ms`: The moment, in milliseconds since 1970.
- `zone`: An IANA zone name, `"UTC"` or `"local"`.

## Return values

Seconds east of UTC: `-18000` in Lima, `3600` in Madrid in winter.

## Errors

Throws an `Error` with area `"time"` for an unknown zone.

## Examples

**Example #1**

```c
int t = rfc3339_parse("2026-12-20T23:14:41Z");
print(time_offset(t, "America/Lima"), time_offset(t, "Europe/Madrid"));
```

The above example will output:

```text
-18000 3600
```

---

Part of [Time zones and RFC 3339](../time.md).
