# wg_done

**wg_done** — Tell a wait group one spin finished

## Description

```c
func wg_done(wg WaitGroup)
```

The same as `wg_add(wg, -1)`.

## Parameters

- `wg`: The wait group.

## Return values

Nothing.

## Errors

Throws an `Error` with area `"sync"` if called more times than `wg_add` expected.

## See also

- [wg_add](wg_add.md)
- [wg_wait](wg_wait.md)

---

Part of [Sync](../sync.md).
