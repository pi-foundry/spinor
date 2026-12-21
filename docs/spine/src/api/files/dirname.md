# dirname

**dirname** — A path without its last part

## Description

```c
func dirname(path string) string
```

## Parameters

- `path`: The path.

## Return values

The folder part, as in PHP: `"."` for a bare name.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(dirname("/a/b/c.txt"), dirname("notes.md"));
```

The above example will output:

```text
/a/b .
```

---

Part of [Files and folders](../files.md).
