# strchr

**strchr** — Find the first position of a character

## Description

```c
func strchr(s string, c char) int?
```

Looks for the character `c` in `s`, from the start.

## Parameters

- `s`: The string to search.
- `c`: The character to find.

## Return values

The position of the first `c` as an `int?`, or `nil` if there is none.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(strchr("banana", 'n'), strchr("abc", 'z'));
int? at = strchr("key=value", '=');
if (at != nil) {
    print(substr("key=value", 0, at));
}
```

The above example will output:

```text
2 nil
key
```

---

Part of [Strings and characters](../strings.md).
