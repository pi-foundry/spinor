# implode

**implode** — Join a list of strings

## Description

```c
func implode(sep string, parts list string) string
```

The reverse of `explode`: joins `parts` with `sep` between them.

## Parameters

- `sep`: The text to put between the parts.
- `parts`: The strings to join.

## Return values

The joined string.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(implode(", ", ["red", "green", "blue"]));
```

The above example will output:

```text
red, green, blue
```

---

Part of [Strings and characters](../strings.md).
