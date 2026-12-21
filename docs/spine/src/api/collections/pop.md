# pop

**pop** — Remove and return the last element, in place

## Description

```c
func pop(xs &list T) T
```

## Parameters

- `xs`: A list variable, field or element; it changes.

## Return values

The element that was last.

## Errors

Throws an `Error` with area `"list"` on an empty list.

## Examples

**Example #1: A list as a stack**

```c
list string stack = [];
stack = append(stack, "a");
stack = append(stack, "b");
print(pop(stack), stack);
try {
    pop(stack);
    pop(stack);
} catch (Error e) {
    print(e.msg);
}
```

The above example will output:

```text
b ["a"]
pop from an empty list
```

---

Part of [Collections](../collections.md).
