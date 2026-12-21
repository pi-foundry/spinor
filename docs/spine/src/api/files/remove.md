# remove

**remove** — Delete a file or an empty folder

## Description

```c
func remove(path string)
```

## Parameters

- `path`: The path.

## Return values

Nothing.

## Errors

Throws an `Error` with area `"file"` if the path does not exist or cannot be removed.

## Examples

**Example #1**

```c
file_put_contents("tmp.txt", "x");
remove("tmp.txt");
print(file_exists("tmp.txt"));
```

The above example will output:

```text
false
```

---

Part of [Files and folders](../files.md).
