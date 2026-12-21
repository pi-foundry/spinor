# argc

**argc** — How many command-line arguments there are

## Description

```c
func argc() int
```

Counts the program's own file too, as C does: `spine prog.spn a b` gives 3.

## Parameters

This function has no parameters.

## Return values

The number of arguments, at least 1.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(argc());
```

The above example will output:

```text
1
```

---

Part of [System and time](../system.md).
