//! Measure what the worker threads buy: CPU-bound spins, then many small
//! spins that talk over channels, each with 1 worker and with all CPUs.
//!
//! cargo run --release -p spinor --example parallel

use std::time::{Duration, Instant};

use spinor::{Chan, Config};

fn work(n: u64) -> u64 {
    let mut x = 0u64;
    for i in 0..n {
        x = x.wrapping_mul(6364136223846793005).wrapping_add(i);
    }
    std::hint::black_box(x)
}

fn cpu_bound(config: Config, spins: usize) -> Duration {
    let start = Instant::now();
    spinor::run_with(config, move || {
        let done = Chan::new(spins);
        for _ in 0..spins {
            let done = done.clone();
            spinor::spin(move || {
                work(50_000_000);
                done.send(()).unwrap();
            });
        }
        for _ in 0..spins {
            done.recv().unwrap();
        }
    })
    .unwrap();
    start.elapsed()
}

fn spawn_and_talk(config: Config, spins: usize) -> Duration {
    let start = Instant::now();
    spinor::run_with(config, move || {
        let out = Chan::new(0);
        for i in 0..spins as u64 {
            let out = out.clone();
            spinor::spin(move || out.send(work(1_000) ^ i).unwrap());
        }
        for _ in 0..spins {
            out.recv().unwrap();
        }
    })
    .unwrap();
    start.elapsed()
}

fn main() {
    let cpus = std::thread::available_parallelism().map_or(1, |n| n.get());
    println!("CPUs: {cpus}");
    for (name, f, n) in [
        (
            "cpu-bound spins",
            cpu_bound as fn(Config, usize) -> Duration,
            cpus * 2,
        ),
        ("spawn + unbuffered send", spawn_and_talk, 20_000),
    ] {
        let one = f(Config::default().workers(1), n);
        let two = f(Config::default().workers(2), n);
        println!("  2 workers {two:.2?}");
        let all = f(Config::default().workers(cpus), n);
        let speedup = one.as_secs_f64() / all.as_secs_f64();
        println!(
            "{name} ({n}): 1 worker {one:.2?}, {cpus} workers {all:.2?}, speedup {speedup:.2}x"
        );
    }
}
