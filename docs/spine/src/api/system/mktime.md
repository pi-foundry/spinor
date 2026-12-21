# mktime

**mktime** — A Tm in the local time zone back to Unix seconds

## Description

```c
func mktime(tm Tm) int
```

The reverse of `localtime`. Fields out of range carry over, as in C, so day
32 of January is the 1st of February: a simple way to add days.

## Parameters

- `tm`: The date and time, in the machine's time zone.

## Return values

The time in Unix seconds.

## Errors

None: this function does not throw.

## Examples

**Example #1: Day 32 of January**

```c
Tm t = localtime(time());
t.tm_year = 126;
t.tm_mon = 0;
t.tm_mday = 32;
t.tm_hour = 12;
t.tm_min = 0;
t.tm_sec = 0;
print(strftime("%Y-%m-%d is a %A", localtime(mktime(t))));
```

The above example will output:

```text
2026-02-01 is a Sunday
```

---

Part of [System and time](../system.md).
