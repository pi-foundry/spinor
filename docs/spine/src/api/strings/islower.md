# islower

**islower** — Whether a char is a lower-case letter

## Description

```c
func islower(c char) bool
```

## Parameters

- `c`: The character to test.

## Return values

`true` or `false`.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(islower('a'), islower('A'));
```

The above example will output:

```text
true false
```

---

Part of [Strings and characters](../strings.md).
