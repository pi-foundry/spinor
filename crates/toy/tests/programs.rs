//! Run whole programs, including the files in `examples/`, and compare output.

use std::cell::RefCell;
use std::rc::Rc;

use toy::{Options, RunError};

fn run_with(src: &str, options: &Options) -> (String, Result<(), RunError>) {
    let program = toy::compile(src).unwrap_or_else(|e| panic!("compile errors: {e:?}"));
    let buf = Rc::new(RefCell::new(Vec::<u8>::new()));
    let out: toy::Output = buf.clone();
    let result = toy::interp::run(&program, out, options);
    let text = String::from_utf8(buf.borrow().clone()).unwrap();
    (text, result)
}

fn run(src: &str) -> (String, Result<(), RunError>) {
    run_with(src, &Options::default())
}

fn run_ok(src: &str) -> String {
    let (out, result) = run(src);
    result.unwrap_or_else(|e| panic!("{e}\noutput so far:\n{out}"));
    out
}

fn example(name: &str) -> String {
    let path = format!("{}/../../examples/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

#[test]
fn arithmetic_strings_and_functions() {
    let out = run_ok(
        r#"
        fn fib(n) { if (n < 2) { return n; } return fib(n - 1) + fib(n - 2); }
        fn main() {
            print(fib(15), 7 / 2, 7 % 2, -3 * 2, 1 < 2 && !false);
            print("a" + "b", len("héllo"), nil == nil, 1 == "1");
            let x = 1;
            { let x = 2; print(x); }
            print(x);
        }"#,
    );
    assert_eq!(out, "610 3 1 -6 true\nab 5 true false\n2\n1\n");
}

#[test]
fn example_interleave() {
    let out = run_ok(&example("interleave.toy"));
    let want =
        "main is done; run() waits for the spins\nc 0\na 0\nb 0\nc 1\na 1\nb 1\nc 2\na 2\nb 2\n";
    assert_eq!(out, want);
}

#[test]
fn example_pingpong() {
    let out = run_ok(&example("pingpong.toy"));
    assert_eq!(
        out,
        "ping 0\npong 1\nping 2\npong 3\nping 4\npong 5\nfinal 6\n"
    );
}

#[test]
fn example_pipeline() {
    let out = run_ok(&example("pipeline.toy"));
    assert_eq!(
        out,
        "square 1\nsquare 4\nsquare 9\nsquare 16\nsquare 25\ntotal 55\n"
    );
}

#[test]
fn example_sleepsort() {
    assert_eq!(run_ok(&example("sleepsort.toy")), "1\n2\n5\n7\n9\n");
}

#[test]
fn example_many() {
    assert_eq!(
        run_ok(&example("many.toy")),
        "sum of squares below 10000 is 333283335000\n"
    );
}

#[test]
fn example_deadlock() {
    let (out, result) = run(&example("deadlock.toy"));
    assert_eq!(out, "waiting...\n");
    assert!(
        matches!(result, Err(RunError::Deadlock { blocked: 2 })),
        "{result:?}"
    );
}

#[test]
fn example_busy_spins_take_turns() {
    // The exact interleaving depends on timing, so only check that the two
    // busy spins took turns at least once before either finished.
    let out = run_ok(&example("busy.toy"));
    let lines: Vec<&str> = out.lines().collect();
    let first_done = lines.iter().position(|l| l.ends_with("done")).unwrap();
    let before: Vec<&str> = lines[..first_done].iter().map(|l| &l[..1]).collect();
    assert!(before.contains(&"x") && before.contains(&"y"), "{out}");
}

#[test]
fn spin_arguments_are_evaluated_by_the_parent() {
    let out = run_ok(
        r#"
        fn show(v) { print(v); }
        fn main() { let i = 1; spin show(i); i = 2; }"#,
    );
    assert_eq!(out, "1\n");
}

#[test]
fn runtime_errors_stop_the_program_with_a_position() {
    let cases = [
        ("fn main() { print(1 / 0); }", "division by zero"),
        ("fn main() { print(y); }", "undefined variable `y`"),
        (
            "fn main() { let c = chan(0); close(c); c <- 1; }",
            "send on closed channel",
        ),
        (
            "fn main() { let c = chan(0); close(c); close(c); }",
            "close of closed channel",
        ),
        ("fn main() { if (1) { } }", "condition must be a bool"),
        (
            "fn f() { return 1 + \"a\"; } fn main() { spin f(); }",
            "cannot use Add on int and string",
        ),
        (
            "fn main() { print(9223372036854775807 + 1); }",
            "integer overflow",
        ),
    ];
    for (src, want) in cases {
        let (_, result) = run(src);
        match result {
            Err(RunError::Runtime(e)) => assert!(e.msg.contains(want), "{src}: got {e}"),
            other => panic!("{src}: expected a runtime error, got {other:?}"),
        }
    }
}

#[test]
fn deep_recursion_ends_in_a_clean_error() {
    let options = Options {
        stack_size: 512 * 1024,
        ..Options::default()
    };
    let (_, result) = run_with("fn f(n) { return f(n + 1); } fn main() { f(0); }", &options);
    match result {
        Err(RunError::Runtime(e)) => assert!(e.msg.starts_with("stack overflow"), "{e}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn receive_on_closed_channel_gives_nil() {
    let out = run_ok("fn main() { let c = chan(1); c <- 5; close(c); print(<-c, <-c); }");
    assert_eq!(out, "5 nil\n");
}

#[test]
fn compile_errors_are_reported_before_running() {
    let errors = toy::compile("fn main() { nope(1); }").unwrap_err();
    assert_eq!(errors[0].to_string(), "1:13: unknown function `nope`");
    let errors = toy::compile("fn main() {\n  let = 1;\n}").unwrap_err();
    assert_eq!(
        errors[0].to_string(),
        "2:7: expected a name after `let`, found `=`"
    );
}
