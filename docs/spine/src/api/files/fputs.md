# fputs

**fputs** — Write a string to a file

## Description

```c
func fputs(s string, f File) int
```

Unlike `puts`, it adds no newline. Note the order of the parameters, which follows C.

## Parameters

- `s`: The text.
- `f`: The file.

## Return values

A non-negative number, as in C.

## Errors

Throws an `Error` with area `"file"` on a closed file.

## Examples

**Example #1**

```c
fputs("no newline here", stdout);
fputs("\n", stdout);
```

The above example will output:

```text
no newline here
```

---

Part of [Files and folders](../files.md).
