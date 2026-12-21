# wg_add

**wg_add** — Expect more spins

## Description

```c
func wg_add(wg WaitGroup, n int)
```

Adds `n` to the count. Call it before `spin`, not inside the new spin, so `wg_wait` cannot miss it.

## Parameters

- `wg`: The wait group.
- `n`: How many more spins to wait for; negative counts some as done.

## Return values

Nothing.

## Errors

Throws an `Error` with area `"sync"` if the count would go below 0.

## See also

- [wg_new](wg_new.md)
- [wg_done](wg_done.md)

---

Part of [Sync](../sync.md).
