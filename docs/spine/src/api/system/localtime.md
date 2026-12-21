# localtime

**localtime** — Unix seconds to a Tm in the local time zone

## Description

```c
func localtime(t int) Tm
```

## Parameters

- `t`: A time in Unix seconds.

## Return values

A `Tm` with the date and time at `t` in the machine's time zone.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
Tm now = localtime(time());
print(now.tm_year + 1900 >= 2026, now.tm_mon >= 0 && now.tm_mon <= 11);
```

The above example will output:

```text
true true
```

---

Part of [System and time](../system.md).
