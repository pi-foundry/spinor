//! End-to-end tests: real stacks and real switches.

use std::cell::{Cell, RefCell};
use std::panic::{self, AssertUnwindSafe};
use std::rc::Rc;
use std::time::{Duration, Instant};

use spinor::{Chan, Config, RunError};

fn log() -> Rc<RefCell<Vec<String>>> {
    Rc::new(RefCell::new(Vec::new()))
}

#[test]
fn main_spin_runs_and_run_returns() {
    let ran = Rc::new(Cell::new(false));
    let r = ran.clone();
    spinor::run(move || r.set(true)).unwrap();
    assert!(ran.get());
}

#[test]
fn main_spin_has_id_one_and_live_count_is_tracked() {
    spinor::run(|| {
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
    spinor::run(move || {
        for name in ["a", "b"] {
            let o = o.clone();
            spinor::spin(move || {
                for i in 0..3 {
                    o.borrow_mut().push(format!("{name}{i}"));
                    spinor::yield_now();
                }
            });
        }
    })
    .unwrap();
    assert_eq!(*out.borrow(), ["b0", "a0", "b1", "a1", "b2", "a2"]);
}

#[test]
fn run_waits_for_all_spins_after_main_returns() {
    let count = Rc::new(Cell::new(0));
    let c = count.clone();
    spinor::run(move || {
        for _ in 0..3 {
            let c = c.clone();
            spinor::spin(move || {
                spinor::yield_now();
                c.set(c.get() + 1);
            });
        }
    })
    .unwrap();
    assert_eq!(count.get(), 3);
}

#[test]
fn ten_thousand_spins_alive_at_once() {
    let total = Rc::new(Cell::new(0u64));
    let t = total.clone();
    spinor::run(move || {
        let done = Chan::new(0);
        for i in 0..10_000u64 {
            let (t, done) = (t.clone(), done.clone());
            spinor::spin(move || {
                spinor::yield_now();
                t.set(t.get() + i);
                done.send(()).unwrap();
            });
        }
        assert_eq!(spinor::live_spins(), 10_001);
        for _ in 0..10_000 {
            done.recv().unwrap();
        }
    })
    .unwrap();
    assert_eq!(total.get(), (0..10_000u64).sum());
}

#[test]
fn spins_can_start_spins() {
    let depth = Rc::new(Cell::new(0));
    fn chain(n: u32, depth: Rc<Cell<u32>>) {
        depth.set(depth.get().max(n));
        if n < 50 {
            spinor::spin(move || chain(n + 1, depth));
        }
    }
    let d = depth.clone();
    spinor::run(move || chain(0, d)).unwrap();
    assert_eq!(depth.get(), 50);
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
fn sleeping_spins_wake_in_deadline_order() {
    let out = log();
    let o = out.clone();
    let started = Instant::now();
    spinor::run(move || {
        for ms in [30u64, 10, 20] {
            let o = o.clone();
            spinor::spin(move || {
                spinor::sleep(Duration::from_millis(ms));
                o.borrow_mut().push(ms.to_string());
            });
        }
    })
    .unwrap();
    assert_eq!(*out.borrow(), ["10", "20", "30"]);
    let elapsed = started.elapsed();
    assert!(elapsed >= Duration::from_millis(30), "{elapsed:?}");
    assert!(
        elapsed < Duration::from_millis(500),
        "sleeps ran one after another: {elapsed:?}"
    );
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
        spinor::run(|| {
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
    let config = Config::default().time_slice(Duration::from_millis(1));
    let flag = Rc::new(Cell::new(false));
    let f = flag.clone();
    spinor::run_with(config, move || {
        let setter = f.clone();
        spinor::spin(move || setter.set(true));
        // Without maybe_yield this loop would never end.
        while !f.get() {
            spinor::maybe_yield();
        }
    })
    .unwrap();
    assert!(flag.get());
}

#[test]
fn unbuffered_ping_pong() {
    let rounds = Rc::new(Cell::new(0));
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
        r.set(n);
    })
    .unwrap();
    assert_eq!(rounds.get(), 1_000);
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
            g.borrow_mut().push(v.to_string());
        }
        assert!(ch.is_closed());
    })
    .unwrap();
    let want: Vec<String> = (0..10).map(|i| i.to_string()).collect();
    assert_eq!(*got.borrow(), want);
}

#[test]
fn close_wakes_a_parked_sender_with_its_value() {
    spinor::run(|| {
        let ch = Chan::new(0);
        let tx = ch.clone();
        let result = Rc::new(RefCell::new(None));
        let res = result.clone();
        spinor::spin(move || {
            *res.borrow_mut() = Some(tx.send("lost"));
        });
        spinor::yield_now(); // let the sender park
        ch.close().unwrap();
        spinor::yield_now(); // let it see the close
        let sent = result.borrow_mut().take().unwrap();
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
