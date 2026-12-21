# strcmp

**strcmp** — Compare two strings

## Description

```c
func strcmp(a string, b string) int
```

Compares `a` and `b` character by character, as C's `strcmp` does, so it can order strings.

## Parameters

- `a`: The first string.
- `b`: The second string.

## Return values

Below 0 if `a` comes first, 0 if they are equal, above 0 if `b` comes first. As in C, the number is the difference between the first two characters that differ, so test its sign, not its size.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(strcmp("apple", "cherry"), strcmp("b", "a"), strcmp("x", "x"));
if (strcmp("ana", "luis") < 0) {
    print("ana comes first");
}
```

The above example will output:

```text
-2 1 0
ana comes first
```

---

Part of [Strings and characters](../strings.md).
