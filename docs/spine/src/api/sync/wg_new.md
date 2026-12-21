# wg_new

**wg_new** — Make a wait group

## Description

```c
func wg_new() WaitGroup
```

## Parameters

This function has no parameters.

## Return values

A new `WaitGroup` with a count of 0.

## Errors

None: this function does not throw.

## Examples

**Example #1: Waiting for three spins**

```c
func work(id int, wg WaitGroup, out chan int) {
    out <- id * 10;
    wg_done(wg);
    return;
}

func main() {
    WaitGroup wg = wg_new();
    chan int out = chan(3);
    for (int i = 1; i <= 3; i = i + 1) {
        wg_add(wg, 1);
        spin work(i, wg, out);
    }
    wg_wait(wg);
    close(out);
    int total = 0;
    for (int v in out) {
        total = total + v;
    }
    print(total);
    return;
}
```

The above example will output:

```text
60
```

---

Part of [Sync](../sync.md).
