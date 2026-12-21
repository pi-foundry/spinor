# strstr

**strstr** — Find a string inside another

## Description

```c
func strstr(s string, part string) int?
```

Looks for `part` inside `s`.

## Parameters

- `s`: The string to search.
- `part`: The string to find.

## Return values

The position where `part` starts as an `int?`, or `nil` if it is not there.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(strstr("hello world", "world"), strstr("hello", "bye"));
```

The above example will output:

```text
6 nil
```

---

Part of [Strings and characters](../strings.md).
