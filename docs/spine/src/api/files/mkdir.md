# mkdir

**mkdir** — Make a folder

## Description

```c
func mkdir(path string)
```

## Parameters

- `path`: The new folder's path; its parent must exist.

## Return values

Nothing.

## Errors

Throws an `Error` with area `"file"` if the folder exists or cannot be made.

## Examples

**Example #1**

```c
mkdir("photos");
print(is_dir("photos"));
rmdir("photos");
```

The above example will output:

```text
true
```

---

Part of [Files and folders](../files.md).
