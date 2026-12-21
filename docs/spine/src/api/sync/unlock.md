# unlock

**unlock** — Give a lock back

## Description

```c
func unlock(m Mutex)
```

## Parameters

- `m`: The mutex.

## Return values

Nothing.

## Errors

Throws an `Error` with area `"sync"` if `m` is not locked.

## Examples

**Example #1**

```c
Mutex m = mutex_new();
try {
    unlock(m);
} catch (Error e) {
    print(e.msg);
}
```

The above example will output:

```text
unlock of a mutex that is not locked
```

---

Part of [Sync](../sync.md).
