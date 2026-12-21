# fflush

**fflush** — Write out a file's buffered output

## Description

```c
func fflush(f File)
```

Useful before another program reads the file, or with `stdout` to show a prompt before reading input.

## Parameters

- `f`: The file.

## Return values

Nothing.

## Errors

Throws an `Error` with area `"file"` if the output cannot be written.

## Examples

**Example #1**

```c
fprintf(stdout, "Saving... ");
fflush(stdout);
puts("done");
```

The above example will output:

```text
Saving... done
```

---

Part of [Files and folders](../files.md).
