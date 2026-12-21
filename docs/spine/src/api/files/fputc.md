# fputc

**fputc** — Write one character to a file

## Description

```c
func fputc(c char, f File) int
```

## Parameters

- `c`: The character.
- `f`: The file.

## Return values

The character's code.

## Errors

Throws an `Error` with area `"file"` on a closed file.

## Examples

**Example #1**

```c
fputc('A', stdout);
fputc('\n', stdout);
```

The above example will output:

```text
A
```

---

Part of [Files and folders](../files.md).
