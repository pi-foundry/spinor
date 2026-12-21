# fclose

**fclose** — Close a file

## Description

```c
func fclose(f File)
```

Writes out any buffered output and closes the file. Using a `File` after closing it throws.

## Parameters

- `f`: The file.

## Return values

Nothing.

## Errors

Throws an `Error` with area `"file"` if the buffered output cannot be written.

## Examples

**Example #1**

```c
File f = fopen("x.txt", "w");
fclose(f);
try {
    fputs("late", f);
} catch (Error e) {
    print(e.area, e.msg);
}
remove("x.txt");
```

The above example will output:

```text
file fputs: the file is closed
```

---

Part of [Files and folders](../files.md).
