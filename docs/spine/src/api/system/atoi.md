# atoi

**atoi** — Read the integer at the start of a string

## Description

```c
func atoi(s string) int
```

Reads an optional sign and digits at the start of `s`, after any white space, as C's `atoi` does. Anything after them is ignored.

## Parameters

- `s`: The text.

## Return values

The number, or 0 if `s` does not start with one.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(atoi("42abc"), atoi("  -7"), atoi("x"));
```

The above example will output:

```text
42 -7 0
```

---

Part of [System and time](../system.md).
