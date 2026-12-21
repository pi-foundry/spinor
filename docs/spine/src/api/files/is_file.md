# is_file

**is_file** — Whether a path is a file

## Description

```c
func is_file(path string) bool
```

## Parameters

- `path`: The path.

## Return values

`true` for a file; `false` for a folder or nothing.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
file_put_contents("f.txt", "");
print(is_file("f.txt"), is_file("."));
remove("f.txt");
```

The above example will output:

```text
true false
```

---

Part of [Files and folders](../files.md).
