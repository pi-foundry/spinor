# wg_wait

**wg_wait** — Wait until the count reaches 0

## Description

```c
func wg_wait(wg WaitGroup)
```

Pauses the calling spin until every expected spin has called `wg_done`. It returns at once if the count is already 0.

## Parameters

- `wg`: The wait group.

## Return values

Nothing.

## Errors

None: this function does not throw.

## See also

- [wg_new](wg_new.md)
- [wg_done](wg_done.md)

---

Part of [Sync](../sync.md).
