# Sync

Go's `sync.WaitGroup` and `sync.Mutex`, written in Spine itself on
channels. Copies of a `WaitGroup` or `Mutex` share the channel inside, so
passing one to spins works as it does in Go. Most programs need neither:
a channel that collects results is often simpler.

## Types

### WaitGroup

```c
struct WaitGroup {
    chan (int, list chan bool) state;
}
```

Counts spins that are still running. Its field is internal: use the functions below.

### Mutex

```c
struct Mutex {
    chan bool held;
}
```

A lock that one spin at a time can hold. Its field is internal: use `lock` and `unlock`.

## Functions

| Function | Description |
| --- | --- |
| [wg_new](sync/wg_new.md) | Make a wait group |
| [wg_add](sync/wg_add.md) | Expect more spins |
| [wg_done](sync/wg_done.md) | Tell a wait group one spin finished |
| [wg_wait](sync/wg_wait.md) | Wait until the count reaches 0 |
| [mutex_new](sync/mutex_new.md) | Make a lock |
| [lock](sync/lock.md) | Take a lock, waiting if needed |
| [unlock](sync/unlock.md) | Give a lock back |
