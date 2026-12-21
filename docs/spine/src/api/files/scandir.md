# scandir

**scandir** — List a folder

## Description

```c
func scandir(path string) list string
```

## Parameters

- `path`: The folder's path.

## Return values

The names in the folder, sorted, without `.` and `..`.

## Errors

Throws an `Error` with area `"file"` if the folder cannot be read.

## Examples

**Example #1**

```c
mkdir("box");
file_put_contents("box/b.txt", "");
file_put_contents("box/a.txt", "");
print(scandir("box"));
for (string name in scandir("box")) {
    remove("box/" + name);
}
rmdir("box");
```

The above example will output:

```text
["a.txt", "b.txt"]
```

---

Part of [Files and folders](../files.md).
