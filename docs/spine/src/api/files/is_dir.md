# is_dir

**is_dir** — Whether a path is a folder

## Description

```c
func is_dir(path string) bool
```

## Parameters

- `path`: The path.

## Return values

`true` for a folder.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(is_dir("."), is_dir("no-such-folder"));
```

The above example will output:

```text
true false
```

---

Part of [Files and folders](../files.md).
