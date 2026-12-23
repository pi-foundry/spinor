# The pause hook (optional)

Since spinor 0.2.0, the Cargo feature `pause` adds a way to stop every spin
for a moment and look at all of them as plain data. It is off by default.
Without it, none of this code is compiled.

```toml
[dependencies]
spinor = { version = "0.2", features = ["pause"] }
```

## What it gives you

```rust
spinor::run(|| {
    let ch = spinor::Chan::new(1);
    let tx = ch.clone();
    spinor::spin(move || tx.send(1).unwrap());
    spinor::yield_now();

    let paused = spinor::pause_all().unwrap(); // every other spin is still now
    for s in paused.spins() {
        println!("{} is {:?}", s.id, s.state);
    }
    for c in paused.channels() {
        println!("{}: {} of {} buffered, {} senders and {} receivers waiting",
                 c.id, c.len, c.cap, c.senders.len(), c.receivers.len());
    }
    println!("{:?}", paused.run_queue());
    drop(paused); // every spin may run again

    assert_eq!(ch.recv(), Some(1));
})
.unwrap();
```

| Item | What it is |
| --- | --- |
| `pause_all() -> Result<Paused, PauseError>` | Call it from a spin. It waits until every other spin has stopped at a point where it already switches (a yield, a sleep, a channel call), then returns the guard. `NotInSpin` outside a spin, `AlreadyPaused` if a pause is on. |
| `Paused::spins()` | Every live spin, by id: `Running` (only the holder), `Runnable`, `Sending(ChanId)`, `Receiving(ChanId)`, `Sleeping { until }`, or `Parked` (waiting on something the hook cannot name). |
| `Paused::channels()` | Every channel a spin made or used, still alive: id, capacity, values buffered, closed or not, and the spins waiting to send and to receive, oldest first. |
| `Paused::run_queue()` | Per worker, the spins it will take next (a spin it was about to start, its `runnext` slot, its queue), plus the global queue. |
| `Paused::holder()` | The spin that holds the pause. |
| `Chan::id() -> ChanId` | The id that `channels()` uses for this channel. |
| `Chan::view() -> ChanView<T>` (for `T: Clone`) | Everything the channel holds, values included: the buffer, waiting senders with their values, waiting receivers, and results already handed to woken spins that have not run yet. |
| `Chan::from_parts(cap, values)` | A channel that already holds values. For rebuilding a group of spins that a host saved. |

### Values caught between spins

A channel can hold a value that is in neither the buffer nor a spin. When a
sender finds a receiver waiting, it hands the value over and wakes the
receiver. Until the receiver runs, the value sits in the channel as a result
for it (`delivered` in `ChanView`). The same happens the other way: a
receiver that takes a waiting sender's value wakes the sender with `Ok`
(`accepted`). A host that saves a group must give these results to the
rebuilt spins. Otherwise the message is lost, or sent twice.

## What it does not do

It does not save anything. A spin's stack is machine state in native
memory, and Rust cannot turn it into data. The hook lists the structure
around the spins: who waits on what, what is buffered, what runs next. A
host whose spins keep their own state as data (an interpreter, or a
compiler that keeps frames as data) can add its frames to these lists and
save the whole group. It can rebuild the group later with `spin` and
`Chan::from_parts`.

`channels()` does not list the values, because they have each channel's
own type. Use `Chan::view()` on a handle you keep to read them.

## Rules while you hold a pause

- **Do not switch away.** Yielding, sleeping, or a channel call that has to
  wait panics, because no other spin could run to wake you. A send with
  buffer room, or a receive of a buffered value, is fine.
- **Drop the guard soon.** Every other spin waits for it.
- **Outside work goes on.** Threads outside the runtime (`run_outside`)
  keep running and can make spins runnable during the pause.
- **A spin that never switches delays the pause.** spinor has no forced
  preemption, so the pause waits until that spin yields.
- A channel made outside any spin is listed once a spin first uses it.

## Cost

Without the feature: nothing. With it, each time a worker looks for work
it does a few atomic operations, and making a spin or a channel inside a
spin takes one more lock. In a switch-heavy test (eight ping-pong pairs on
four workers, repeated 50 times) the run took about 0.12 s with the
feature on and unused, against 0.10 s without it.
