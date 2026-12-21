# print

**print** — Print values on one line

## Description

```c
func print(values ...any)
```

Writes its arguments to standard output, separated by single spaces, and
ends the line. Any value can be printed: numbers, strings, lists, dicts,
sets, tuples, structs and `nil`. A `float` always shows a decimal point.

## Parameters

- `values`: Zero or more values of any type.

## Return values

Nothing.

## Errors

None: this function does not throw.

## Examples

**Example #1: Printing different values**

```c
print("total:", 3, 2.5, true);
print([1, 2, 3], {"a": 1}, (7, "x"));
print();
print(nil);
```

The above example will output:

```text
total: 3 2.5 true
[1, 2, 3] {"a": 1} (7, "x")

nil
```

---

Part of [Built-ins](../builtins.md).
