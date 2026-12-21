# sort

**sort** — Sort a list in place

## Description

```c
func sort(xs &list T)
```

Sorts numbers, chars, strings, bools, or tuples of those (compared part by
part, so a list of `(name, age)` sorts by name, then age). It takes the
place of C's `qsort`.

## Parameters

- `xs`: A list variable, field or element; it changes.

## Return values

Nothing.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
list int xs = [3, 1, 2];
sort(xs);
list (string, int) people = [("luis", 41), ("ana", 30)];
sort(people);
print(xs, people);
```

The above example will output:

```text
[1, 2, 3] [("ana", 30), ("luis", 41)]
```

---

Part of [Collections](../collections.md).
