# rename

**rename** — Rename or move a file or folder

## Description

```c
func rename(from string, to string)
```

## Parameters

- `from`: The current path.
- `to`: The new path; a file already there is replaced.

## Return values

Nothing.

## Errors

Throws an `Error` with area `"file"` if the system refuses.

## Examples

**Example #1**

```c
file_put_contents("draft.txt", "x");
rename("draft.txt", "final.txt");
print(file_exists("draft.txt"), file_exists("final.txt"));
remove("final.txt");
```

The above example will output:

```text
false true
```

---

Part of [Files and folders](../files.md).
