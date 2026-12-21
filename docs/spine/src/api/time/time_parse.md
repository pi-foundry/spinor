# time_parse

**time_parse** — Read a time with strftime codes

## Description

```c
func time_parse(s string, format string, zone string) int
```

The reverse of `time_format`. A text without an offset of its own (no `%z`) is read as a time in `zone`.

## Parameters

- `s`: The text.
- `format`: Its format, with `%` codes.
- `zone`: The zone for a text without an offset.

## Return values

The time, in milliseconds since 1970.

## Errors

Throws an `Error` with area `"time"` if `s` does not match `format`, or for an unknown zone.

## Examples

**Example #1**

```c
int t = time_parse("2026-12-20 20:30", "%Y-%m-%d %H:%M", "America/Lima");
print(rfc3339(t, "UTC"));
```

The above example will output:

```text
2026-12-21T01:30:00Z
```

---

Part of [Time zones and RFC 3339](../time.md).
