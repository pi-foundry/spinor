# lock

**lock** — Take a lock, waiting if needed

## Description

```c
func lock(m Mutex)
```

Waits until no other spin holds `m`, then holds it. Spins wait without holding their worker thread.

## Parameters

- `m`: The mutex.

## Return values

Nothing.

## Errors

None: this function does not throw.

## See also

- [unlock](unlock.md)
- [mutex_new](mutex_new.md)

---

Part of [Sync](../sync.md).
