# argv

**argv** — The command-line arguments

## Description

```c
func argv() list string
```

The program's own file first, then the arguments after it: `spine prog.spn a b` gives `["prog.spn", "a", "b"]`.

## Parameters

This function has no parameters.

## Return values

A `list string`.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
list string args = argv();
print(args[0]);
for (int i = 1; i < len(args); i = i + 1) {
    print("argument", i, "is", args[i]);
}
```

The above example will output:

```text
example.spn
```

---

Part of [System and time](../system.md).
