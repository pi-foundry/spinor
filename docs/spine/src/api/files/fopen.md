# fopen

**fopen** — Open a file

## Description

```c
func fopen(path string, mode string) File
```

## Parameters

- `path`: The file's path.
- `mode`: `"r"` to read, `"w"` to write from empty, `"a"` to add at the end; each with an optional `+` to do both.

## Return values

An open `File`.

## Errors

Throws an `Error` with area `"file"` if the file cannot be opened: for example, it does not exist and `mode` is `"r"`.

## Examples

**Example #1: Writing, then reading back**

```c
File f = fopen("notes.txt", "w");
fprintf(f, "%d apples\n", 3);
fputs("pears\n", f);
fclose(f);

File r = fopen("notes.txt", "r");
string? line = fgets(r);
while (line != nil) {
    printf("read: %s", (string) line);
    line = fgets(r);
}
fclose(r);
remove("notes.txt");
```

The above example will output:

```text
read: 3 apples
read: pears
```

---

Part of [Files and folders](../files.md).
