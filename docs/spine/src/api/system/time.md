# time

**time** — Now, in seconds since 1970

## Description

```c
func time() int
```

## Parameters

This function has no parameters.

## Return values

Seconds since 1970-01-01 UTC (Unix time).

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
int now = time();
print(now > 1700000000, now == time_ms() / 1000);
```

The above example will output:

```text
true true
```

---

Part of [System and time](../system.md).
