# getcwd

**getcwd** — The current folder

## Description

```c
func getcwd() string
```

## Parameters

This function has no parameters.

## Return values

The absolute path of the current working folder.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(substr(getcwd(), 0, 1));
```

The above example will output:

```text
/
```

---

Part of [Files and folders](../files.md).
