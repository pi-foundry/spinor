# chdir

**chdir** — Change the current folder

## Description

```c
func chdir(path string)
```

Relative paths are read from the current folder. It changes for the whole program, every spin included.

## Parameters

- `path`: The folder to move to.

## Return values

Nothing.

## Errors

Throws an `Error` with area `"file"` if the folder does not exist.

## Examples

**Example #1**

```c
string home = getcwd();
mkdir("inside");
chdir("inside");
print(basename(getcwd()));
chdir(home);
rmdir("inside");
```

The above example will output:

```text
inside
```

---

Part of [Files and folders](../files.md).
