# chan

**chan** — Make a channel

## Description

```c
func chan(capacity int) chan T
```

Makes a new channel. With a capacity of 0, a send waits until another spin
receives the value. With a capacity above 0, up to that many values wait in
the channel before a send has to wait. The type comes from the variable:
declare the channel first, as in `chan int c = chan(0);`.

Send with `c <- v;`, receive with `<-c`, and read until the channel closes
with `for (int v in c) { ... }`.

## Parameters

- `capacity`: How many values may wait in the channel. 0 makes an unbuffered channel.

## Return values

A new, open channel.

## Errors

None: this function does not throw.

## Examples

**Example #1: A buffered channel**

```c
chan string c = chan(2);
c <- "one";
c <- "two";
close(c);
for (string s in c) {
    print(s);
}
```

The above example will output:

```text
one
two
```

---

Part of [Built-ins](../builtins.md).
