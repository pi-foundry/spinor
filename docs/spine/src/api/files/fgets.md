# fgets

**fgets** — Read a line from a file

## Description

```c
func fgets(f File) string?
```

## Parameters

- `f`: The file.

## Return values

The next line with its newline (the last line may have none), or `nil` at the end of the file. Inside a `while (line != nil)` loop, write `(string) line` to use it as a `string`.

## Errors

Throws an `Error` with area `"file"` on a closed file.

## Examples

**Example #1: Reading standard input line by line**

```c
string? line = fgets(stdin);
while (line != nil) {
    printf("> %s", toupper((string) line));
    line = fgets(stdin);
}
```

With this input:

```text
one
two
```

The above example will output:

```text
> ONE
> TWO
```

---

Part of [Files and folders](../files.md).
