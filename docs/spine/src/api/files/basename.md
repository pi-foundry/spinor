# basename

**basename** — The last part of a path

## Description

```c
func basename(path string) string
```

## Parameters

- `path`: The path.

## Return values

The name after the last `/`; a `/` at the end is ignored, as in PHP.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(basename("/a/b/c.txt"), basename("dir/"));
```

The above example will output:

```text
c.txt dir
```

---

Part of [Files and folders](../files.md).
