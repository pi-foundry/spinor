# filesize

**filesize** — A file's size in bytes

## Description

```c
func filesize(path string) int
```

## Parameters

- `path`: The file's path.

## Return values

The size in bytes.

## Errors

Throws an `Error` with area `"file"` if the file does not exist.

## Examples

**Example #1**

```c
file_put_contents("five.txt", "hello");
print(filesize("five.txt"));
remove("five.txt");
```

The above example will output:

```text
5
```

---

Part of [Files and folders](../files.md).
