# div

**div** — Quotient and remainder together

## Description

```c
func div(a int, b int) (int, int)
```

Divides `a` by `b`, as C's `div` does. The quotient rounds toward zero, and the remainder has the sign of `a`.

## Parameters

- `a`: The number to divide.
- `b`: The number to divide by.

## Return values

A tuple `(quotient, remainder)`.

## Errors

Dividing by zero stops the program with a runtime error, as `/` does.

## Examples

**Example #1**

```c
(int, int) qr = div(17, 5);
print(qr, qr.0, qr.1);
print(div(-17, 5));
```

The above example will output:

```text
(3, 2) 3 2
(-3, -2)
```

---

Part of [System and time](../system.md).
