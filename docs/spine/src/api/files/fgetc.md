# fgetc

**fgetc** — Read one character from a file

## Description

```c
func fgetc(f File) int
```

## Parameters

- `f`: The file.

## Return values

The character's code as an `int`, or `EOF` (-1) at the end of the file.

## Errors

Throws an `Error` with area `"file"` on a closed file.

## Examples

**Example #1**

```c
file_put_contents("ab.txt", "ab");
File f = fopen("ab.txt", "r");
print(fgetc(f), fgetc(f), fgetc(f));
fclose(f);
remove("ab.txt");
```

The above example will output:

```text
97 98 -1
```

---

Part of [Files and folders](../files.md).
