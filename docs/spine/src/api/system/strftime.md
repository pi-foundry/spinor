# strftime

**strftime** — A Tm as text

## Description

```c
func strftime(format string, tm Tm) string
```

Formats a time with C's `strftime` codes: `%Y` year, `%m` month, `%d`
day, `%H:%M:%S` time, `%A` weekday, `%B` month name, `%j` day of the year,
`%%` a percent sign, and the rest of C's list.

## Parameters

- `format`: The text, with `%` codes.
- `tm`: The time.

## Return values

The formatted text.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
Tm t = localtime(time());
t.tm_year = 126;
t.tm_mon = 11;
t.tm_mday = 25;
t.tm_hour = 9;
t.tm_min = 5;
t.tm_sec = 0;
t.tm_isdst = -1;
print(strftime("%d %B %Y, %H:%M (%A)", localtime(mktime(t))));
```

The above example will output:

```text
25 December 2026, 09:05 (Friday)
```

---

Part of [System and time](../system.md).
