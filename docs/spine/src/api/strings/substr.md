# substr

**substr** — Part of a string

## Description

```c
func substr(s string, start int, length int) string
```

Works as PHP's `substr`. A negative `start` counts from the end. A
negative `length` leaves that many characters off the end. Positions past
the end are cut to fit, so asking for too much is not an error.

## Parameters

- `s`: The string.
- `start`: Where the part starts: 0 is the first character, -1 the last.
- `length`: How many characters to take; negative to leave some off the end.

## Return values

The part of `s`, possibly empty.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(substr("Hello, world", 7, 5));
print(substr("Hello", -3, 2));
print(substr("Hello", 1, -1));
```

The above example will output:

```text
world
ll
ell
```

---

Part of [Strings and characters](../strings.md).
