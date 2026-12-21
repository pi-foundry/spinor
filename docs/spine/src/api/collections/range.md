# range

**range** — A list of consecutive ints

## Description

```c
func range(start int, end int) list int
```

## Parameters

- `start`: The first number.
- `end`: The number to stop before.

## Return values

The ints from `start` up to, not including, `end`; empty if `end <= start`.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(range(0, 5), range(3, 1));
for (int i in range(1, 4)) {
    print(i * i);
}
```

The above example will output:

```text
[0, 1, 2, 3, 4] []
1
4
9
```

---

Part of [Collections](../collections.md).
