# trim

**trim** — Remove white space at both ends

## Description

```c
func trim(s string) string
```

## Parameters

- `s`: The string.

## Return values

`s` without spaces, tabs and newlines at its start and end.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print("[" + trim("  hi there \n") + "]");
```

The above example will output:

```text
[hi there]
```

---

Part of [Strings and characters](../strings.md).
