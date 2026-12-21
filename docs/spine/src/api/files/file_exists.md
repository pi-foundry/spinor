# file_exists

**file_exists** — Whether something exists at a path

## Description

```c
func file_exists(path string) bool
```

## Parameters

- `path`: The path.

## Return values

`true` for a file or a folder.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(file_exists("."), file_exists("no-such-file"));
```

The above example will output:

```text
true false
```

---

Part of [Files and folders](../files.md).
