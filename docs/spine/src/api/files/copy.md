# copy

**copy** — Copy a file

## Description

```c
func copy(from string, to string)
```

## Parameters

- `from`: The file to copy.
- `to`: The new file; a file already there is replaced.

## Return values

Nothing.

## Errors

Throws an `Error` with area `"file"` if the system refuses.

## Examples

**Example #1**

```c
file_put_contents("a.txt", "same");
copy("a.txt", "b.txt");
print(file_get_contents("b.txt"));
remove("a.txt");
remove("b.txt");
```

The above example will output:

```text
same
```

---

Part of [Files and folders](../files.md).
