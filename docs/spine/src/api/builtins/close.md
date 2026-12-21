# close

**close** — Close a channel

## Description

```c
func close(c chan T)
```

Closes a channel: no more values can be sent. Values already in it can
still be received; after that, `<-c` gives the zero value, `recv`
gives `false`, and a `for (... in c)` loop ends.

## Parameters

- `c`: The channel to close.

## Return values

Nothing.

## Errors

Sending on a closed channel, or closing it twice, stops the program with a runtime error.

## Examples

**Example #1**

```c
chan int c = chan(1);
c <- 7;
close(c);
int v = 0;
print(recv(c, v), v);
print(recv(c, v), v);
```

The above example will output:

```text
true 7
false 7
```

---

Part of [Built-ins](../builtins.md).
