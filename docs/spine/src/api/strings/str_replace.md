# str_replace

**str_replace** — Replace every occurrence of a string

## Description

```c
func str_replace(search string, with string, s string) string
```

Returns `s` with every `search` replaced by `with`. Note the order of the parameters, which follows PHP.

## Parameters

- `search`: The text to look for.
- `with`: The text to put in its place.
- `s`: The string to work on.

## Return values

The new string.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(str_replace("l", "L", "hello"));
```

The above example will output:

```text
heLLo
```

---

Part of [Strings and characters](../strings.md).
