# file_get_contents

**file_get_contents** — Read a whole file

## Description

```c
func file_get_contents(path string) string
```

## Parameters

- `path`: The file's path.

## Return values

The file's text. Bytes that are not UTF-8 become `�`.

## Errors

Throws an `Error` with area `"file"` if the file cannot be read.

## Examples

**Example #1**

```c
file_put_contents("hello.txt", "Hello\nworld\n");
string text = file_get_contents("hello.txt");
print(len(explode("\n", trim(text))), "lines");
remove("hello.txt");
try {
    file_get_contents("missing.txt");
} catch (Error e) {
    print(e.area);
}
```

The above example will output:

```text
2 lines
file
```

---

Part of [Files and folders](../files.md).
