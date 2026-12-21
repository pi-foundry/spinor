# fscanf

**fscanf** — Read formatted values from a file

## Description

```c
func fscanf(f File, format string, vars ...&any) int
```

Works like `scanf`, reading from `f`.

## Parameters

- `f`: The file.
- `format`: What to read.
- `vars`: The variables to fill.

## Return values

How many variables were stored, or `EOF` (-1) at the end of the file.

## Errors

As for `scanf`, and an `Error` with area `"file"` on a closed file.

## Examples

**Example #1**

```c
file_put_contents("scores.txt", "ana 30\nluis 41\n");
File f = fopen("scores.txt", "r");
string name = "";
int score = 0;
while (fscanf(f, "%s %d", &name, &score) == 2) {
    print(name, score);
}
fclose(f);
remove("scores.txt");
```

The above example will output:

```text
ana 30
luis 41
```

---

Part of [Files and folders](../files.md).
