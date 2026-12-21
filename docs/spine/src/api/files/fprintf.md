# fprintf

**fprintf** — Write formatted text to a file

## Description

```c
func fprintf(f File, format string, args ...any) int
```

Formats like `printf`, writing to `f`. `fprintf(stderr, ...)` writes to standard error.

## Parameters

- `f`: The file.
- `format`: The text, with one conversion for each value.
- `args`: The values.

## Return values

The number of bytes written.

## Errors

As for `printf`, and an `Error` with area `"file"` on a closed file.

## Examples

**Example #1**

```c
fprintf(stdout, "%s has %d items\n", "cart", 3);
```

The above example will output:

```text
cart has 3 items
```

---

Part of [Files and folders](../files.md).
