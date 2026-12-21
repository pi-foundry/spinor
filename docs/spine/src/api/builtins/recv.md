# recv

**recv** — Receive, and tell whether the channel is still open

## Description

```c
func recv(c chan T, v T) bool
```

Waits for a value on `c` and stores it in the variable `v`. This is Go's
`v, ok := <-c`: it returns `false` once the channel is closed and empty,
and then leaves `v` as it was.

## Parameters

- `c`: The channel to receive from.
- `v`: A variable, field or element that receives the value.

## Return values

`true` when a value arrived, `false` when the channel is closed and empty.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
chan int c = chan(3);
c <- 1;
c <- 2;
close(c);
int v = 0;
while (recv(c, v)) {
    print("got", v);
}
```

The above example will output:

```text
got 1
got 2
```

---

Part of [Built-ins](../builtins.md).
