//! The optional pause hook (`--features pause`).
#![cfg(feature = "pause")]

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use spinor::{Chan, Config, PauseError, Paused, SpinState};

fn one() -> Config {
    Config::default().workers(1)
}

fn four() -> Config {
    Config::default().workers(4)
}

/// What must hold at every pause, whatever the spins were doing.
fn check(p: &Paused) {
    let spins = p.spins();
    let chans = p.channels();
    let queues = p.run_queue();

    // Exactly one spin runs: the one holding the pause.
    let running: Vec<_> = spins
        .iter()
        .filter(|s| s.state == SpinState::Running)
        .collect();
    assert_eq!(running.len(), 1, "{spins:?}");
    assert_eq!(running[0].id, p.holder());

    // Every runnable spin is in exactly one queue, and every queued spin is runnable.
    let mut queued: Vec<_> = queues.workers.iter().flatten().copied().collect();
    queued.extend(queues.global.iter().copied());
    let queued_set: HashSet<_> = queued.iter().copied().collect();
    assert_eq!(
        queued.len(),
        queued_set.len(),
        "a spin is queued twice: {queues:?}"
    );
    let runnable: HashSet<_> = spins
        .iter()
        .filter(|s| s.state == SpinState::Runnable)
        .map(|s| s.id)
        .collect();
    assert_eq!(runnable, queued_set, "spins {spins:?} queues {queues:?}");

    // Waiting spins match the channels' wait lists, both ways.
    let by_id: HashMap<_, _> = spins.iter().map(|s| (s.id, s.state)).collect();
    for c in &chans {
        assert!(c.len <= c.cap);
        for s in &c.senders {
            assert_eq!(by_id[s], SpinState::Sending(c.id));
        }
        for r in &c.receivers {
            assert_eq!(by_id[r], SpinState::Receiving(c.id));
        }
        // Go's rule: nobody waits to receive while values are buffered.
        assert!(c.receivers.is_empty() || c.len == 0, "{c:?}");
    }
    for s in &spins {
        match s.state {
            SpinState::Sending(id) => {
                assert!(
                    chans
                        .iter()
                        .any(|c| c.id == id && c.senders.contains(&s.id))
                )
            }
            SpinState::Receiving(id) => {
                assert!(
                    chans
                        .iter()
                        .any(|c| c.id == id && c.receivers.contains(&s.id))
                )
            }
            _ => {}
        }
    }
}

/// A producer, a buffered channel and a consumer that adds up what it gets.
fn pipeline(pauses: usize) -> Vec<u64> {
    let out = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&out);
    spinor::run_with(one(), move || {
        let ch = Chan::new(2);
        let tx = ch.clone();
        spinor::spin(move || {
            for i in 1..=20u64 {
                tx.send(i).unwrap();
            }
            tx.close().unwrap();
        });
        let done = Chan::new(0);
        let finished = done.clone();
        spinor::spin(move || {
            let mut sum = 0;
            while let Some(v) = ch.recv() {
                sum += v;
                sink.lock().unwrap().push(sum);
            }
            finished.send(()).unwrap();
        });
        for _ in 0..pauses {
            spinor::yield_now();
            let p = spinor::pause_all().unwrap();
            check(&p);
        }
        done.recv();
    })
    .unwrap();
    Arc::try_unwrap(out).unwrap().into_inner().unwrap()
}

#[test]
fn pausing_a_pipeline_does_not_change_its_output() {
    let plain = pipeline(0);
    assert_eq!(plain.len(), 20);
    assert_eq!(*plain.last().unwrap(), 210);
    for pauses in [1, 3, 10, 40] {
        assert_eq!(pipeline(pauses), plain, "{pauses} pauses");
    }
}

#[test]
fn a_pause_lists_the_exact_state_of_a_small_program() {
    // One worker, so the order is fixed.
    spinor::run_with(one(), || {
        let full = Chan::new(1);
        let empty: Chan<u8> = Chan::new(0);
        let (tx, rx) = (full.clone(), empty.clone());
        let sender = spinor::spin(move || {
            tx.send(1).unwrap();
            tx.send(2).unwrap(); // buffer full: waits
        });
        let receiver = spinor::spin(move || {
            rx.recv(); // nobody sends: waits
        });
        let sleeper = spinor::spin(|| spinor::sleep(Duration::from_millis(200)));
        let idle = spinor::spin(|| {});
        spinor::yield_now(); // let the first three reach their waits

        let p = spinor::pause_all().unwrap();
        check(&p);
        let spins: HashMap<_, _> = p.spins().into_iter().map(|s| (s.id, s.state)).collect();
        assert_eq!(spins[&spinor::current().unwrap()], SpinState::Running);
        assert_eq!(spins[&sender], SpinState::Sending(full.id()));
        assert_eq!(spins[&receiver], SpinState::Receiving(empty.id()));
        assert!(matches!(spins[&sleeper], SpinState::Sleeping { .. }));
        // `idle` already ran and ended.
        assert!(!spins.contains_key(&idle));

        let chans: HashMap<_, _> = p.channels().into_iter().map(|c| (c.id, c)).collect();
        let f = &chans[&full.id()];
        assert_eq!((f.cap, f.len, f.closed), (1, 1, false));
        assert_eq!(f.senders, vec![sender]);
        let e = &chans[&empty.id()];
        assert_eq!(e.receivers, vec![receiver]);
        drop(p);

        // Let everything finish.
        assert_eq!(full.recv(), Some(1));
        assert_eq!(full.recv(), Some(2));
        empty.send(0).unwrap();
    })
    .unwrap();
}

#[test]
fn many_pauses_while_four_workers_run_many_spins() {
    let total = Arc::new(Mutex::new(0u64));
    let sum = Arc::clone(&total);
    spinor::run_with(four(), move || {
        let ch = Chan::new(8);
        let done = Chan::new(0);
        for k in 0..16u64 {
            let tx = ch.clone();
            spinor::spin(move || {
                for i in 0..200u64 {
                    tx.send(k * 1000 + i).unwrap();
                    if i % 7 == 0 {
                        spinor::yield_now();
                    }
                }
            });
        }
        for _ in 0..4 {
            let rx = ch.clone();
            let sum = Arc::clone(&sum);
            let done = done.clone();
            spinor::spin(move || {
                let mut local = 0;
                for _ in 0..800 {
                    local += rx.recv().unwrap();
                }
                *sum.lock().unwrap() += local;
                done.send(()).unwrap();
            });
        }
        let mut pauses = 0;
        for _ in 0..4 {
            // Pause as often as we can while the others work.
            for _ in 0..25 {
                let p = spinor::pause_all().unwrap();
                check(&p);
                assert_eq!(p.spins().len(), spinor::live_spins());
                pauses += 1;
                drop(p);
                spinor::yield_now();
            }
            done.recv();
        }
        assert_eq!(pauses, 100);
    })
    .unwrap();
    let expect: u64 = (0..16u64)
        .map(|k| (0..200u64).map(|i| k * 1000 + i).sum::<u64>())
        .sum();
    assert_eq!(*total.lock().unwrap(), expect);
}

#[test]
fn pause_needs_a_spin_and_only_one_at_a_time() {
    assert_eq!(spinor::pause_all().unwrap_err(), PauseError::NotInSpin);
    spinor::run(|| {
        let p = spinor::pause_all().unwrap();
        assert_eq!(spinor::pause_all().unwrap_err(), PauseError::AlreadyPaused);
        drop(p);
        let again = spinor::pause_all().unwrap();
        drop(again);
    })
    .unwrap();
}

#[test]
fn yielding_while_holding_a_pause_panics_instead_of_hanging() {
    let result = std::panic::catch_unwind(|| {
        spinor::run_with(four(), || {
            spinor::spin(|| spinor::sleep(Duration::from_millis(1)));
            let _p = spinor::pause_all().unwrap();
            spinor::yield_now();
        })
    });
    let payload = result.unwrap_err();
    let msg = payload
        .downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_default();
    assert!(msg.contains("holds a pause"), "{msg}");
}

#[test]
fn a_leaked_pause_ends_when_its_spin_ends() {
    spinor::run_with(four(), || {
        let done = Chan::new(0);
        let tx = done.clone();
        spinor::spin(move || {
            std::mem::forget(spinor::pause_all().unwrap());
        });
        spinor::spin(move || tx.send(()).unwrap());
        done.recv();
    })
    .unwrap();
}

#[test]
fn from_parts_rebuilds_a_buffered_channel() {
    spinor::run(|| {
        let ch = Chan::from_parts(3, [10, 20]);
        assert_eq!((ch.cap(), ch.len()), (3, 2));
        ch.send(30).unwrap();
        assert_eq!(ch.recv(), Some(10));
        assert_eq!(ch.recv(), Some(20));
        assert_eq!(ch.recv(), Some(30));
        let p = spinor::pause_all().unwrap();
        assert!(p.channels().iter().any(|c| c.id == ch.id() && c.len == 0));
    })
    .unwrap();
}

#[test]
#[should_panic(expected = "3 values for a buffer of 2")]
fn from_parts_refuses_too_many_values() {
    let _ = Chan::from_parts(2, [1, 2, 3]);
}

#[test]
fn channels_made_outside_a_spin_are_listed_once_a_spin_uses_them() {
    let ch: Chan<u8> = Chan::new(1);
    ch.send(7).unwrap(); // outside any spin: not known yet
    let inner = ch.clone();
    spinor::run(move || {
        let p = spinor::pause_all().unwrap();
        assert!(!p.channels().iter().any(|c| c.id == inner.id()));
        drop(p);
        assert_eq!(inner.recv(), Some(7));
        let p = spinor::pause_all().unwrap();
        assert!(p.channels().iter().any(|c| c.id == inner.id()));
    })
    .unwrap();
}

#[test]
fn dropped_channels_leave_the_list() {
    spinor::run(|| {
        for _ in 0..200 {
            let ch: Chan<u8> = Chan::new(0);
            drop(ch);
        }
        let kept: Chan<u8> = Chan::new(0);
        let p = spinor::pause_all().unwrap();
        let chans = p.channels();
        assert_eq!(chans.len(), 1);
        assert_eq!(chans[0].id, kept.id());
    })
    .unwrap();
}

#[test]
fn view_shows_values_caught_between_spins() {
    spinor::run_with(one(), || {
        // A receiver waits; then we send straight to it. Until it runs, the
        // value is neither buffered nor with the receiver.
        let ch: Chan<u32> = Chan::new(0);
        let rx = ch.clone();
        let receiver = spinor::spin(move || {
            rx.recv();
        });
        spinor::yield_now(); // receiver parks
        ch.send(5).unwrap(); // handed over, receiver woken but not run
        let p = spinor::pause_all().unwrap();
        let v = ch.view();
        assert!(v.buffer.is_empty() && v.receivers.is_empty());
        assert_eq!(v.delivered, vec![(receiver, Some(5))]);
        let states: HashMap<_, _> = p.spins().into_iter().map(|s| (s.id, s.state)).collect();
        assert_eq!(states[&receiver], SpinState::Runnable);
        drop(p);

        // A full buffer and a waiting sender, then a receive: the sender's
        // value moves into the buffer and the sender is woken but not run.
        let b = Chan::from_parts(1, [1u32]);
        let tx = b.clone();
        let sender = spinor::spin(move || tx.send(2).unwrap());
        spinor::yield_now(); // sender parks with 2
        let p = spinor::pause_all().unwrap();
        assert_eq!(b.view().senders, vec![(sender, 2)]);
        drop(p);
        assert_eq!(b.recv(), Some(1));
        let p = spinor::pause_all().unwrap();
        let v = b.view();
        assert_eq!(v.buffer, vec![2]);
        assert_eq!(v.accepted, vec![(sender, Ok(()))]);
        drop(p);
        assert_eq!(b.recv(), Some(2));
    })
    .unwrap();
}
