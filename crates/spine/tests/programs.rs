//! Run whole Spine programs, including the files in `examples/`, on one
//! worker thread (fixed order) and on four (real parallelism).

use std::sync::{Arc, Mutex};

use spine::{Options, RunError};

fn options(workers: usize) -> Options {
    Options {
        workers,
        ..Options::default()
    }
}

fn run_with(src: &str, options: &Options) -> (String, Result<(), RunError>) {
    let program = spine::compile(src).unwrap_or_else(|e| panic!("compile errors: {e:?}"));
    let buf = Arc::new(Mutex::new(Vec::<u8>::new()));
    let out: spine::Output = buf.clone();
    let result = spine::interp::run(&program, out, options);
    let text = String::from_utf8(buf.lock().unwrap().clone()).unwrap();
    (text, result)
}

fn run_ok(src: &str, workers: usize) -> String {
    let (out, result) = run_with(src, &options(workers));
    result.unwrap_or_else(|e| panic!("{e}\noutput so far:\n{out}"));
    out
}

fn sorted(text: &str) -> Vec<&str> {
    let mut lines: Vec<&str> = text.lines().collect();
    lines.sort();
    lines
}

fn example(name: &str) -> String {
    let path = format!("{}/../../examples/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

#[test]
fn arithmetic_strings_structs_and_functions() {
    let out = run_ok(
        r#"
        struct Pair { int a; string b; }
        func fib(n int) int {
            if (n < 2) { return n; }
            return fib(n - 1) + fib(n - 2);
        }
        func swap(p Pair) Pair {
            p.a = -p.a;
            return p;
        }
        func main() {
            print(fib(15), 7 / 2, 7 % 2, -3 * 2, 1 < 2 && !false);
            print("a" + "b", len("héllo"));
            int x = 1;
            { int x = 2; print(x); }
            print(x);
            Pair p = Pair{a: 5, b: "five"};
            Pair q = swap(p);
            print(p, q, p == q, p == Pair{a: 5, b: "five"});
            bool unset;
            string empty;
            print(unset, len(empty));
            return;
        }"#,
        1,
    );
    let want = "610 3 1 -6 true\nab 5\n2\n1\n\
                Pair{a: 5, b: \"five\"} Pair{a: -5, b: \"five\"} false true\nfalse 0\n";
    assert_eq!(out, want);
}

#[test]
fn example_interleave_one_worker_has_a_fixed_order() {
    let out = run_ok(&example("interleave.spn"), 1);
    let want = "main is done; the program waits for the spins\nc 0\na 0\nb 0\nc 1\na 1\nb 1\nc 2\na 2\nb 2\n";
    assert_eq!(out, want);
}

#[test]
fn example_interleave_four_workers_prints_every_line() {
    let out = run_ok(&example("interleave.spn"), 4);
    let want = run_ok(&example("interleave.spn"), 1);
    assert_eq!(sorted(&out), sorted(&want));
}

#[test]
fn example_pingpong_on_one_and_four_workers() {
    let want = "ping 0\npong 1\nping 2\npong 3\nping 4\npong 5\nfinal 6\n";
    assert_eq!(run_ok(&example("pingpong.spn"), 1), want);
    for _ in 0..20 {
        assert_eq!(run_ok(&example("pingpong.spn"), 4), want);
    }
}

#[test]
fn example_pipeline_on_one_and_four_workers() {
    let want = "square 1\nsquare 4\nsquare 9\nsquare 16\nsquare 25\ntotal 55\n";
    assert_eq!(run_ok(&example("pipeline.spn"), 1), want);
    assert_eq!(run_ok(&example("pipeline.spn"), 4), want);
}

#[test]
fn example_sleepsort() {
    assert_eq!(run_ok(&example("sleepsort.spn"), 1), "1\n2\n5\n7\n9\n");
    // On four busy workers, spins start at slightly different times, so a
    // 10 ms gap is not always enough to keep the order under heavy load.
    let out = run_ok(&example("sleepsort.spn"), 4);
    assert_eq!(sorted(&out), ["1", "2", "5", "7", "9"]);
}

#[test]
fn example_structs_copies_values() {
    let out = run_ok(&example("structs.spn"), 4);
    let lines = sorted(&out);
    assert_eq!(
        lines,
        [
            "ann is at Point{x: 1, y: 2}",
            "ann is at Point{x: 2, y: 4}",
            "bob is at Point{x: 11, y: 12}",
            "bob is at Point{x: 12, y: 14}",
            "origin is still Point{x: 0, y: 0}",
        ]
    );
    assert!(out.ends_with("origin is still Point{x: 0, y: 0}\n"));
}

#[test]
fn example_many_and_parallel_give_the_same_answer_on_any_worker_count() {
    for workers in [1, 4] {
        assert_eq!(
            run_ok(&example("many.spn"), workers),
            "sum of squares below 10000 is 333283335000\n"
        );
        assert_eq!(
            run_ok(&example("parallel.spn"), workers),
            "checksum 4829153\n"
        );
    }
}

#[test]
fn example_deadlock() {
    for workers in [1, 4] {
        let (out, result) = run_with(&example("deadlock.spn"), &options(workers));
        assert_eq!(out, "waiting...\n");
        assert!(
            matches!(result, Err(RunError::Deadlock { blocked: 2 })),
            "{result:?}"
        );
    }
}

#[test]
fn example_busy_spins_take_turns_on_one_worker() {
    // The exact interleaving depends on timing, so only check that the two
    // busy spins took turns at least once before either finished.
    let out = run_ok(&example("busy.spn"), 1);
    let lines: Vec<&str> = out.lines().collect();
    let first_done = lines.iter().position(|l| l.ends_with("done")).unwrap();
    let before: Vec<&str> = lines[..first_done].iter().map(|l| &l[..1]).collect();
    assert!(before.contains(&"x") && before.contains(&"y"), "{out}");
}

#[test]
fn spin_arguments_are_copied_by_the_parent() {
    let out = run_ok(
        r#"
        struct Box { int v; }
        func show(b Box, done chan bool) { print(b.v); done <- true; return; }
        func main() {
            chan bool done = chan(0);
            Box b = Box{v: 1};
            spin show(b, done);
            b.v = 2;
            <-done;
            print(b.v);
            return;
        }"#,
        4,
    );
    assert_eq!(out, "1\n2\n");
}

#[test]
fn closed_channels() {
    let out = run_ok(
        r#"
        func main() {
            chan int c = chan(1);
            c <- 5;
            close(c);
            int v = 7;
            bool first = recv(c, v);
            print(first, v);
            bool second = recv(c, v);
            print(second, v, <-c);
            return;
        }"#,
        1,
    );
    assert_eq!(out, "true 5\nfalse 5 0\n");
}

#[test]
fn runtime_errors_stop_the_program_with_a_position() {
    let cases = [
        (
            "func main() { int z = 0; print(1 / z); return; }",
            "division by zero",
        ),
        (
            "func main() { chan int c = chan(0); close(c); c <- 1; return; }",
            "send on closed channel",
        ),
        (
            "func main() { chan int c = chan(0); close(c); close(c); return; }",
            "close of closed channel",
        ),
        (
            "func main() { print(9223372036854775807 + 1); return; }",
            "integer overflow",
        ),
        (
            "func f() { int z = 0; print(z / z); return; } func main() { spin f(); return; }",
            "division by zero",
        ),
        (
            "func main() { sleep(-1); return; }",
            "sleep needs milliseconds",
        ),
    ];
    for (src, want) in cases {
        for workers in [1, 4] {
            let (_, result) = run_with(src, &options(workers));
            match result {
                Err(RunError::Runtime(e)) => assert!(e.msg.contains(want), "{src}: got {e}"),
                other => panic!("{src}: expected a runtime error, got {other:?}"),
            }
        }
    }
}

#[test]
fn deep_recursion_ends_in_a_clean_error() {
    let options = Options {
        stack_size: 512 * 1024,
        ..options(1)
    };
    let src = "func f(n int) int { return f(n + 1); } func main() { print(f(0)); return; }";
    let (_, result) = run_with(src, &options);
    match result {
        Err(RunError::Runtime(e)) => assert!(e.msg.starts_with("stack overflow"), "{e}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn compile_errors_are_reported_before_running() {
    let first = |src: &str| spine::compile(src).unwrap_err()[0].to_string();
    assert_eq!(
        first("func main() { nope(1); return; }"),
        "1:15: unknown function `nope`"
    );
    assert_eq!(
        first("func main() {\n  int = 1;\n}"),
        "2:7: expected a name for the variable, found `=`"
    );
    assert_eq!(
        first("func main() { print(1); }"),
        "1:1: function `main` must end with `return;` on every path"
    );
    assert_eq!(
        first("struct box { int v; } func main() { return; }"),
        "1:8: struct names start with a capital letter: `box`"
    );
}

#[test]
fn for_in_reads_a_channel_until_it_is_closed() {
    let src = r#"
func produce(out chan int) {
    for (int i = 1; i <= 4; i = i + 1) {
        out <- i * 10;
    }
    close(out);
    return;
}

func main() {
    chan int c = chan(0);
    spin produce(c);
    int total = 0;
    for (int v in c) {
        if (v == 20) {
            continue;
        }
        total = total + v;
    }
    print(total);
    chan string words = chan(3);
    words <- "a";
    words <- "b";
    words <- "c";
    for (string w in words) {
        print(w);
        if (w == "b") {
            break;
        }
    }
    print(len(words));
    return;
}
"#;
    for workers in [1, 4] {
        assert_eq!(run_ok(src, workers), "80\na\nb\n1\n");
    }
}
