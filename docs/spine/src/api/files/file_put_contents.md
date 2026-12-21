# file_put_contents

**file_put_contents** — Write a whole file

## Description

```c
func file_put_contents(path string, data string) int
```

Creates the file, or replaces what it held.

## Parameters

- `path`: The file's path.
- `data`: The text to write.

## Return values

The number of bytes written.

## Errors

Throws an `Error` with area `"file"` if the file cannot be written.

## Examples

**Example #1**

```c
print(file_put_contents("greeting.txt", "¡Hola!"));
remove("greeting.txt");
```

The above example will output:

```text
7
```

---

Part of [Files and folders](../files.md).
