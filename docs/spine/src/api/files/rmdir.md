# rmdir

**rmdir** — Remove an empty folder

## Description

```c
func rmdir(path string)
```

## Parameters

- `path`: The folder's path.

## Return values

Nothing.

## Errors

Throws an `Error` with area `"file"` if the folder is not empty or does not exist.

## Examples

**Example #1**

```c
mkdir("empty");
rmdir("empty");
print(file_exists("empty"));
```

The above example will output:

```text
false
```

---

Part of [Files and folders](../files.md).
