# strrchr

**strrchr** — Find the last position of a character

## Description

```c
func strrchr(s string, c char) int?
```

Looks for the character `c` in `s`, from the end.

## Parameters

- `s`: The string to search.
- `c`: The character to find.

## Return values

The position of the last `c` as an `int?`, or `nil` if there is none.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
string path = "docs/spine/api.md";
int? slash = strrchr(path, '/');
if (slash != nil) {
    print(slash, substr(path, slash + 1, 100));
}
```

The above example will output:

```text
10 api.md
```

---

Part of [Strings and characters](../strings.md).
