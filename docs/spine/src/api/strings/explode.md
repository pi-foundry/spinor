# explode

**explode** — Split a string into a list

## Description

```c
func explode(sep string, s string) list string
```

Splits `s` at each `sep`, as PHP's `explode` does. Two separators in a row give an empty string between them.

## Parameters

- `sep`: The separator.
- `s`: The string to split.

## Return values

The parts, as a `list string`.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(explode(",", "a,b,,c"));
for (string word in explode(" ", "one two three")) {
    print(toupper(word));
}
```

The above example will output:

```text
["a", "b", "", "c"]
ONE
TWO
THREE
```

---

Part of [Strings and characters](../strings.md).
