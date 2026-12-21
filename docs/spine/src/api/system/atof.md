# atof

**atof** — Read the float at the start of a string

## Description

```c
func atof(s string) float
```

Reads a number at the start of `s` as C's `atof` does, in every form C accepts: `1.5`, `1e3`, `0x1p4`, `inf`, `nan`.

## Parameters

- `s`: The text.

## Return values

The number, or 0.0 if `s` does not start with one.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(atof("1e3"), atof("3.5kg"), atof("abc"));
```

The above example will output:

```text
1000.0 3.5 0.0
```

---

Part of [System and time](../system.md).
