# reduce

**reduce** — Fold a list into one value

## Description

```c
func reduce(xs list T, init U, f func(U, T) U) U
```

Starts from `init` and calls `f(acc, x)` for each element in order, passing the result on as `acc`: `f(f(init, xs[0]), xs[1])` and so on.

## Parameters

- `xs`: The list.
- `init`: The starting value; it is the result for an empty list.
- `f`: A function of the value so far and the next element.

## Return values

The last value of `acc`.

## Errors

Whatever `f` throws goes on to the caller unchanged.

## Examples

**Example #1**

```c
list int xs = [5, 3, 8, 1];
print(reduce(xs, 0, func (acc int, x int) int { return acc + x; }));
print(reduce(["a", "b", "c"], "", func (acc string, s string) string { return s + acc; }));
```

The above example will output:

```text
17
cba
```

---

Part of [Collections](../collections.md).
