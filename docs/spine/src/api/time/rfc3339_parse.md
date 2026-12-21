# rfc3339_parse

**rfc3339_parse** — Read RFC 3339 text

## Description

```c
func rfc3339_parse(s string) int
```

The text must carry its own offset (`Z` or `-05:00`), so the result does not depend on the machine's zone. For other formats, use `time_parse`.

## Parameters

- `s`: Text such as `2026-12-20T18:14:41-05:00`.

## Return values

The time, in milliseconds since 1970.

## Errors

Throws an `Error` with area `"time"` if `s` is not RFC 3339.

## Examples

**Example #1**

```c
int a = rfc3339_parse("2026-12-20T23:14:41.512Z");
int b = rfc3339_parse("2026-12-20T18:14:41.512-05:00");
print(a, a == b);
try {
    rfc3339_parse("yesterday");
} catch (Error e) {
    print(e.area);
}
```

The above example will output:

```text
1797808481512 true
time
```

---

Part of [Time zones and RFC 3339](../time.md).
