# mutex_new

**mutex_new** — Make a lock

## Description

```c
func mutex_new() Mutex
```

## Parameters

This function has no parameters.

## Return values

A new, unlocked `Mutex`.

## Errors

None: this function does not throw.

## Examples

**Example #1: Guarding a shared resource**

```c
func report(id int, m Mutex, wg WaitGroup) {
    lock(m);
    printf("spin %d has the lock\n", id);
    unlock(m);
    wg_done(wg);
    return;
}

func main() {
    Mutex m = mutex_new();
    WaitGroup wg = wg_new();
    wg_add(wg, 2);
    spin report(1, m, wg);
    spin report(2, m, wg);
    wg_wait(wg);
    return;
}
```

---

Part of [Sync](../sync.md).
