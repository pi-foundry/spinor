# feof

**feof** — Whether a read reached the end of a file

## Description

```c
func feof(f File) bool
```

As in C, it turns true only after a read has tried to go past the end.

## Parameters

- `f`: The file.

## Return values

`true` once a read hit the end.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
file_put_contents("one.txt", "x");
File f = fopen("one.txt", "r");
fgetc(f);
print(feof(f));
fgetc(f);
print(feof(f));
fclose(f);
remove("one.txt");
```

The above example will output:

```text
false
true
```

---

Part of [Files and folders](../files.md).
