//! End-to-end tests: real stacks and real switches.

use std::panic::{self, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use spinor::{Chan, Config, RunError};

type Log = Arc<Mutex<Vec<String>>>;

fn log() -> Log {
    Arc::new(Mutex::new(Vec::new()))
}

fn push(log: &Log, s: String) {
    log.lock().unwrap().push(s);
}

fn one() -> Config {
    Config::default().workers(1)
}

fn four() -> Config {
    Config::default().workers(4)
}

#[test]
fn main_spin_runs_and_run_returns() {
    let ran = Arc::new(AtomicBool::new(false));
    let r = ran.clone();
    spinor::run(move || r.store(true, SeqCst)).unwrap();
    assert!(ran.load(SeqCst));
}

#[test]
fn main_spin_has_id_one_and_live_count_is_tracked() {
    spinor::run_with(one(), || {
        assert_eq!(spinor::current().unwrap().as_u64(), 1);
        assert_eq!(spinor::live_spins(), 1);
        let child = spinor::spin(|| {});
        assert_eq!(child.as_u64(), 2);
        assert_eq!(spinor::live_spins(), 2);
    })
    .unwrap();
    assert_eq!(spinor::current(), None);
    assert_eq!(spinor::live_spins(), 0);
}

#[test]
fn yielding_spins_interleave_and_newest_runs_first() {
    // Like Go, a new spin goes to `runnext`, so the last one created runs
    // first, and each yield sends a spin to the back of the queue.
    let out = log();
    let o = out.clone();
    spinor::run_with(one(), move || {
        for name in ["a", "b"] {
            let o = o.clone();
            spinor::spin(move || {
                for i in 0..3 {
                    push(&o, format!("{name}{i}"));
                    spinor::yield_now();
                }
            });
        }
    })
    .unwrap();
    assert_eq!(*out.lock().unwrap(), ["b0", "a0", "b1", "a1", "b2", "a2"]);
}

#[test]
fn run_waits_for_all_spins_after_main_returns() {
    let count = Arc::new(AtomicU32::new(0));
    let c = count.clone();
    spinor::run(move || {
        for _ in 0..3 {
            let c = c.clone();
            spinor::spin(move || {
                spinor::yield_now();
                c.fetch_add(1, SeqCst);
            });
        }
    })
    .unwrap();
    assert_eq!(count.load(SeqCst), 3);
}

#[test]
fn ten_thousand_spins_alive_at_once() {
    let total = Arc::new(AtomicU64::new(0));
    let t = total.clone();
    spinor::run(move || {
        let done = Chan::new(0);
        for i in 0..10_000u64 {
            let (t, done) = (t.clone(), done.clone());
            spinor::spin(move || {
                spinor::yield_now();
                t.fetch_add(i, SeqCst);
                done.send(()).unwrap();
            });
        }
        assert!(spinor::live_spins() > 1);
        for _ in 0..10_000 {
            done.recv().unwrap();
        }
    })
    .unwrap();
    assert_eq!(total.load(SeqCst), (0..10_000u64).sum());
}

#[test]
fn spins_can_start_spins() {
    let depth = Arc::new(AtomicU32::new(0));
    fn chain(n: u32, depth: Arc<AtomicU32>) {
        depth.fetch_max(n, SeqCst);
        if n < 50 {
            spinor::spin(move || chain(n + 1, depth));
        }
    }
    let d = depth.clone();
    spinor::run(move || chain(0, d)).unwrap();
    assert_eq!(depth.load(SeqCst), 50);
}

#[test]
fn deep_recursion_fits_in_the_default_stack() {
    fn sum(n: u64) -> u64 {
        // A frame with some weight, so the stack really grows.
        let pad = std::hint::black_box([n; 8]);
        if n == 0 { 0 } else { pad[0] + sum(n - 1) }
    }
    spinor::run(|| assert_eq!(sum(1_000), 500_500)).unwrap();
}

#[test]
fn timers_due_together_run_in_deadline_order() {
    // The only worker is held up (as on a busy machine) until all three
    // timers are due; they must still run in deadline order.
    let out = log();
    let o = out.clone();
    spinor::run_with(Config::default().workers(1), move || {
        for ms in [3u64, 1, 2] {
            let o = o.clone();
            spinor::spin(move || {
                spinor::sleep(Duration::from_millis(ms));
                push(&o, ms.to_string());
            });
        }
        // Let the three spins start and go to sleep, then block the thread.
        spinor::yield_now();
        std::thread::sleep(Duration::from_millis(20));
    })
    .unwrap();
    assert_eq!(*out.lock().unwrap(), ["1", "2", "3"]);
}

#[test]
fn sleeping_spins_wake_in_deadline_order() {
    let out = log();
    let o = out.clone();
    // When each spin went to sleep and when it woke.
    let times = Arc::new(Mutex::new(Vec::new()));
    let t = times.clone();
    // One worker: timers that fall due together on a busy machine still run
    // in deadline order (several workers could run them at the same time).
    spinor::run_with(one(), move || {
        for ms in [30u64, 10, 20] {
            let (o, t) = (o.clone(), t.clone());
            spinor::spin(move || {
                let start = Instant::now();
                spinor::sleep(Duration::from_millis(ms));
                let end = Instant::now();
                assert!(end - start >= Duration::from_millis(ms));
                push(&o, ms.to_string());
                t.lock().unwrap().push((start, end));
            });
        }
    })
    .unwrap();
    assert_eq!(*out.lock().unwrap(), ["10", "20", "30"]);
    // The sleeps overlapped: every spin was asleep before the first woke.
    // (A time limit on the whole run fails on busy CI machines.)
    let times = times.lock().unwrap();
    let last_start = times.iter().map(|t| t.0).max().unwrap();
    let first_end = times.iter().map(|t| t.1).min().unwrap();
    assert!(last_start < first_end, "the sleeps ran one after another");
}

#[test]
fn blocked_spins_are_reported_as_deadlock() {
    let result = spinor::run(|| {
        let ch: Chan<i32> = Chan::new(0);
        let rx = ch.clone();
        spinor::spin(move || {
            rx.recv();
        });
        ch.recv();
    });
    assert!(
        matches!(result, Err(RunError::Deadlock { blocked: 2 })),
        "{result:?}"
    );
    // The thread can start a new runtime afterwards.
    spinor::run(|| {}).unwrap();
}

#[test]
fn nested_run_is_refused() {
    spinor::run(|| {
        assert!(matches!(spinor::run(|| {}), Err(RunError::Nested)));
    })
    .unwrap();
}

#[test]
fn panic_in_a_spin_unwinds_out_of_run() {
    let result = panic::catch_unwind(AssertUnwindSafe(|| {
        spinor::run_with(one(), || {
            spinor::spin(|| panic!("boom"));
            spinor::yield_now();
            unreachable!("main must not resume after the panic");
        })
    }));
    let payload = result.expect_err("the panic should reach the caller");
    assert_eq!(payload.downcast_ref::<&str>(), Some(&"boom"));
    // The runtime pointer was reset during unwinding.
    spinor::run(|| {}).unwrap();
}

#[test]
fn maybe_yield_stops_a_busy_spin() {
    let config = one().time_slice(Duration::from_millis(1));
    let flag = Arc::new(AtomicBool::new(false));
    let f = flag.clone();
    spinor::run_with(config, move || {
        let setter = f.clone();
        spinor::spin(move || setter.store(true, SeqCst));
        // Without maybe_yield this loop would never end.
        while !f.load(SeqCst) {
            spinor::maybe_yield();
        }
    })
    .unwrap();
    assert!(flag.load(SeqCst));
}

#[test]
fn unbuffered_ping_pong() {
    let rounds = Arc::new(AtomicU32::new(0));
    let r = rounds.clone();
    spinor::run(move || {
        let ping = Chan::new(0);
        let pong = Chan::new(0);
        let (ping2, pong2) = (ping.clone(), pong.clone());
        spinor::spin(move || {
            while let Some(n) = ping2.recv() {
                pong2.send(n + 1).unwrap();
            }
        });
        let mut n = 0;
        for _ in 0..1_000 {
            ping.send(n).unwrap();
            n = pong.recv().unwrap();
        }
        ping.close().unwrap();
        r.store(n, SeqCst);
    })
    .unwrap();
    assert_eq!(rounds.load(SeqCst), 1_000);
}

#[test]
fn buffered_pipeline_with_close() {
    let got = log();
    let g = got.clone();
    spinor::run(move || {
        let ch = Chan::new(3);
        let tx = ch.clone();
        spinor::spin(move || {
            for i in 0..10 {
                tx.send(i).unwrap();
            }
            tx.close().unwrap();
        });
        while let Some(v) = ch.recv() {
            push(&g, v.to_string());
        }
        assert!(ch.is_closed());
    })
    .unwrap();
    let want: Vec<String> = (0..10).map(|i| i.to_string()).collect();
    assert_eq!(*got.lock().unwrap(), want);
}

#[test]
fn close_wakes_a_parked_sender_with_its_value() {
    spinor::run_with(one(), || {
        let ch = Chan::new(0);
        let tx = ch.clone();
        let result = Arc::new(Mutex::new(None));
        let res = result.clone();
        spinor::spin(move || {
            *res.lock().unwrap() = Some(tx.send("lost"));
        });
        spinor::yield_now(); // let the sender park
        ch.close().unwrap();
        spinor::yield_now(); // let it see the close
        let sent = result.lock().unwrap().take().unwrap();
        assert_eq!(sent.unwrap_err().0, "lost");
        assert!(ch.close().is_err());
    })
    .unwrap();
}

#[test]
fn non_blocking_channel_use_outside_a_spin() {
    let ch = Chan::new(1);
    ch.send(7).unwrap();
    assert_eq!(ch.len(), 1);
    assert_eq!(ch.recv(), Some(7));
    ch.close().unwrap();
    assert_eq!(ch.recv(), None);
}

#[test]
fn small_stacks_are_allowed() {
    let config = Config::default().stack_size(16 * 1024);
    spinor::run_with(config, || {
        spinor::spin(spinor::yield_now);
    })
    .unwrap();
}

#[test]
fn stack_remaining_shrinks_as_the_stack_grows() {
    assert_eq!(spinor::stack_remaining(), None);
    spinor::run(|| {
        let top = spinor::stack_remaining().unwrap();
        assert!(top > 200 * 1024 && top <= 256 * 1024, "{top}");
        fn deeper(n: u32) -> usize {
            let pad = std::hint::black_box([0u8; 1024]);
            if n == 0 {
                spinor::stack_remaining().unwrap() + usize::from(pad[0])
            } else {
                deeper(n - 1)
            }
        }
        let low = deeper(20);
        assert!(top - low >= 20 * 1024, "{top} {low}");
    })
    .unwrap();
}

// ---- Thread pool tests ----

#[test]
fn spins_run_on_several_threads() {
    let names = Arc::new(Mutex::new(std::collections::HashSet::new()));
    let n = names.clone();
    spinor::run_with(four(), move || {
        assert_eq!(spinor::workers(), 4);
        let done = Chan::new(0);
        for _ in 0..64 {
            let (n, done) = (n.clone(), done.clone());
            spinor::spin(move || {
                // Busy for a moment so idle workers steal the others.
                let t = Instant::now();
                while t.elapsed() < Duration::from_millis(2) {
                    std::hint::spin_loop();
                }
                n.lock().unwrap().insert(std::thread::current().id());
                done.send(()).unwrap();
            });
        }
        for _ in 0..64 {
            done.recv().unwrap();
        }
    })
    .unwrap();
    assert!(
        names.lock().unwrap().len() > 1,
        "all spins ran on one thread"
    );
}

#[test]
#[ignore = "timing test: run alone with `cargo test --release -- --ignored`"]
fn cpu_bound_spins_run_in_parallel() {
    fn work() -> u64 {
        let mut x = 0u64;
        for i in 0..30_000_000u64 {
            x = x.wrapping_mul(6364136223846793005).wrapping_add(i);
        }
        std::hint::black_box(x)
    }
    let time = |config: Config| {
        let start = Instant::now();
        spinor::run_with(config, || {
            for _ in 0..4 {
                spinor::spin(|| {
                    work();
                });
            }
        })
        .unwrap();
        start.elapsed()
    };
    let serial = time(one());
    let parallel = time(four());
    eprintln!("4 CPU-bound spins: 1 worker {serial:?}, 4 workers {parallel:?}");
    if std::thread::available_parallelism().map_or(1, |n| n.get()) >= 4 {
        assert!(
            parallel * 2 < serial,
            "no speedup: {serial:?} vs {parallel:?}"
        );
    }
}

#[test]
fn ping_pong_across_threads_many_times() {
    for _ in 0..50 {
        let count = Arc::new(AtomicU32::new(0));
        let c = count.clone();
        spinor::run_with(four(), move || {
            let pairs = 8;
            let done = Chan::new(pairs);
            for _ in 0..pairs {
                let (ping, pong) = (Chan::new(0), Chan::new(0));
                let (ping2, pong2, c) = (ping.clone(), pong.clone(), c.clone());
                spinor::spin(move || {
                    while let Some(n) = ping2.recv() {
                        pong2.send(n + 1).unwrap();
                    }
                });
                let done = done.clone();
                spinor::spin(move || {
                    let mut n = 0u32;
                    for _ in 0..200 {
                        ping.send(n).unwrap();
                        n = pong.recv().unwrap();
                    }
                    ping.close().unwrap();
                    c.fetch_add(n, SeqCst);
                    done.send(()).unwrap();
                });
            }
            for _ in 0..pairs {
                done.recv().unwrap();
            }
        })
        .unwrap();
        assert_eq!(count.load(SeqCst), 8 * 200);
    }
}

#[test]
fn buffered_fan_in_from_many_spins() {
    let sum = Arc::new(AtomicU64::new(0));
    let s = sum.clone();
    spinor::run_with(four(), move || {
        let ch = Chan::new(16);
        for p in 0..32u64 {
            let ch = ch.clone();
            spinor::spin(move || {
                for i in 0..1_000u64 {
                    ch.send(p * 1_000 + i).unwrap();
                    if i % 100 == 0 {
                        spinor::yield_now();
                    }
                }
            });
        }
        for _ in 0..32_000 {
            s.fetch_add(ch.recv().unwrap(), SeqCst);
        }
    })
    .unwrap();
    assert_eq!(sum.load(SeqCst), (0..32_000u64).sum());
}

#[test]
fn sleeps_and_deadlock_with_four_workers() {
    let out = log();
    let o = out.clone();
    let started = Instant::now();
    spinor::run_with(four(), move || {
        for ms in [40u64, 10, 25] {
            let o = o.clone();
            spinor::spin(move || {
                spinor::sleep(Duration::from_millis(ms));
                // When the machine is busy, the three can fall due together
                // and run on different workers at once, so record how long
                // each slept rather than the order they print in.
                push(
                    &o,
                    format!("{ms} {}", started.elapsed().as_millis() >= ms as u128),
                );
            });
        }
    })
    .unwrap();
    let mut got = out.lock().unwrap().clone();
    got.sort_by_key(|s| s.split(' ').next().unwrap().parse::<u64>().unwrap());
    assert_eq!(got, ["10 true", "25 true", "40 true"]);

    let result = spinor::run_with(four(), || {
        let ch: Chan<i32> = Chan::new(0);
        for _ in 0..3 {
            let rx = ch.clone();
            spinor::spin(move || {
                rx.recv();
            });
        }
        spinor::sleep(Duration::from_millis(5));
        ch.recv();
    });
    assert!(
        matches!(result, Err(RunError::Deadlock { blocked: 4 })),
        "{result:?}"
    );
}

#[test]
fn a_thread_outside_the_runtime_can_wake_a_spin() {
    // A buffered send never waits, so a plain thread may do it. If a spin
    // is parked on the channel, the send hands the value over and wakes it.
    let ch = Chan::new(1);
    let tx = ch.clone();
    let sender = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(20));
        tx.send(99).unwrap();
    });
    let got = Arc::new(AtomicU32::new(0));
    let g = got.clone();
    spinor::run_with(four(), move || {
        let g2 = g.clone();
        spinor::spin(move || g2.store(ch.recv().unwrap(), SeqCst));
        // Keep a timer pending; otherwise the runtime would see only
        // blocked spins and report a deadlock (it cannot know about the
        // outside thread).
        while g.load(SeqCst) == 0 {
            spinor::sleep(Duration::from_millis(1));
        }
    })
    .unwrap();
    sender.join().unwrap();
    assert_eq!(got.load(SeqCst), 99);
}

#[test]
fn panic_in_a_spin_with_four_workers() {
    let result = panic::catch_unwind(AssertUnwindSafe(|| {
        spinor::run_with(four(), || {
            for i in 0..8 {
                spinor::spin(move || {
                    spinor::yield_now();
                    if i == 5 {
                        panic!("boom {i}");
                    }
                });
            }
        })
    }));
    let payload = result.expect_err("the panic should reach the caller");
    assert_eq!(
        payload.downcast_ref::<String>().map(String::as_str),
        Some("boom 5")
    );
    spinor::run_with(four(), || {}).unwrap();
}

#[test]
fn outside_work_is_not_a_deadlock() {
    // The only spin waits on a channel that a plain thread fills later.
    // Without the guard this would be reported as a deadlock.
    let result = spinor::run_with(Config::default().workers(2), || {
        let ch = Chan::new(1);
        let tx = ch.clone();
        let guard = spinor::outside_work();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(30));
            tx.send(5).unwrap();
            drop(guard);
        });
        assert_eq!(ch.recv(), Some(5));
    });
    assert!(result.is_ok(), "{result:?}");
}

#[test]
fn deadlock_found_after_outside_work_ends() {
    let result = spinor::run_with(Config::default().workers(1), || {
        spinor::run_outside(|| std::thread::sleep(Duration::from_millis(5)));
        let ch: Chan<i32> = Chan::new(0);
        ch.recv();
    });
    assert!(
        matches!(result, Err(RunError::Deadlock { blocked: 1 })),
        "{result:?}"
    );
}

#[test]
fn run_outside_runs_in_parallel_with_spins() {
    let result = spinor::run_with(Config::default().workers(1), || {
        let ticks = Chan::new(100);
        let tx = ticks.clone();
        spinor::spin(move || {
            for i in 0..5 {
                tx.send(i).unwrap();
                spinor::sleep(Duration::from_millis(2));
            }
            tx.close().unwrap();
        });
        // One worker, yet the spin above keeps running while this one waits.
        let got = spinor::run_outside(|| {
            std::thread::sleep(Duration::from_millis(40));
            "done"
        });
        assert_eq!(got, "done");
        assert_eq!(ticks.len(), 5);
        assert_eq!(spinor::run_outside(|| 2 + 2), 4);
    });
    assert!(result.is_ok(), "{result:?}");
}

#[test]
fn run_outside_carries_panics() {
    let result = panic::catch_unwind(|| {
        spinor::run_with(Config::default().workers(1), || {
            spinor::run_outside(|| panic!("outside boom"));
        })
    });
    let payload = result.expect_err("the panic should reach run_with's caller");
    assert_eq!(payload.downcast_ref::<&str>(), Some(&"outside boom"));
}
