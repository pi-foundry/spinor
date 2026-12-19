//! Profiling aid: many small spins sending to one receiver.
use spinor::{Chan, Config};
fn main() {
    let workers: usize = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(4);
    let t = std::time::Instant::now();
    spinor::run_with(Config::default().workers(workers), || {
        let out = Chan::new(0);
        for i in 0..20_000u64 {
            let out = out.clone();
            spinor::spin(move || out.send(i).unwrap());
        }
        for _ in 0..20_000 {
            out.recv().unwrap();
        }
    })
    .unwrap();
    eprintln!("{workers} workers: {:?}", t.elapsed());
}
