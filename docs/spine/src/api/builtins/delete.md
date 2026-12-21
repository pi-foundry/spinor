# delete

**delete** — Remove a dict key, a set element or a list element

## Description

```c
func delete(xs T, key K)
```

Changes its first argument in place: removes the key `key` from a dict,
the element `key` from a set, or the element at index `key` from a list.
Removing a key that is not there does nothing.

## Parameters

- `xs`: A variable, field or element holding a dict, set or list.
- `key`: The dict key, the set element, or the list index.

## Return values

Nothing.

## Errors

A list index out of range stops the program with a runtime error.

## Examples

**Example #1**

```c
dict string int ages = {"ana": 30, "luis": 41};
delete(ages, "ana");
list string xs = ["a", "b", "c"];
delete(xs, 0);
print(ages, xs);
```

The above example will output:

```text
{"luis": 41} ["b", "c"]
```

---

Part of [Built-ins](../builtins.md).
