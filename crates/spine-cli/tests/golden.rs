//! Whole-output tests: every `examples/**/NAME.spn` runs on one worker (a
//! fixed order), and its output must match `examples/NAME.out` exactly.
//! A program that must fail also has `examples/NAME.err` with the error.
//! A program whose line order depends on timing (time slices) says so in a
//! line `// golden: any order`; its lines are compared sorted.
//! A program that reads input gets `examples/NAME.in` as its standard
//! input; any other program gets an empty one. The tests run in UTC, so
//! `localtime` gives the same fields on every machine.
//!
//! After an intended change of output, regenerate the files with
//! `SPINE_BLESS=1 cargo test -p spine-lang-cli --test golden`, then read the
//! diff before committing.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use spine::Options;

fn examples_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

/// Run one program on one worker, with the standard library as the
/// `spine` command loads it; return its output and its error, if any.
fn run(src: &str, input: &str) -> (String, Option<String>) {
    let lib = spine_stdlib::library();
    let program = match spine::compile_with(src, &lib) {
        Ok(program) => program,
        Err(errors) => {
            let text: Vec<String> = errors.iter().map(ToString::to_string).collect();
            return (String::new(), Some(text.join("\n")));
        }
    };
    let buf = Arc::new(Mutex::new(Vec::<u8>::new()));
    let out: spine::Output = buf.clone();
    let options = Options {
        workers: 1,
        input: Some(Arc::new(spine::input::Input::from_text(input))),
        ..Options::default()
    };
    let result = spine::interp::run_with(&program, &lib, out, &options);
    let text = String::from_utf8(buf.lock().unwrap().clone()).unwrap();
    (text, result.err().map(|e| e.to_string()))
}

fn sorted(text: &str) -> String {
    let mut lines: Vec<&str> = text.lines().collect();
    lines.sort_unstable();
    lines.iter().map(|line| format!("{line}\n")).collect()
}

#[test]
fn every_example_matches_its_saved_output() {
    // SAFETY: this is the only test in this binary, and it sets TZ before
    // any thread or time function starts.
    unsafe { std::env::set_var("TZ", "UTC") };
    let bless = std::env::var_os("SPINE_BLESS").is_some();
    // `examples/` and its folders, such as `examples/classics/`.
    let mut dirs = vec![examples_dir()];
    let mut paths: Vec<PathBuf> = Vec::new();
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                dirs.push(path);
            } else if path.extension().is_some_and(|ext| ext == "spn") {
                paths.push(path);
            }
        }
    }
    paths.sort();
    assert!(!paths.is_empty(), "no examples found");

    let mut failures = Vec::new();
    for path in &paths {
        let src = fs::read_to_string(path).unwrap();
        let input = fs::read_to_string(path.with_extension("in")).unwrap_or_default();
        let (out, err) = run(&src, &input);
        let out_path = path.with_extension("out");
        let err_path = path.with_extension("err");
        if bless {
            fs::write(&out_path, &out).unwrap();
            match &err {
                Some(err) => fs::write(&err_path, format!("{err}\n")).unwrap(),
                None => {
                    let _ = fs::remove_file(&err_path);
                }
            }
            continue;
        }
        let name = path.file_name().unwrap().to_string_lossy();
        let want_out = fs::read_to_string(&out_path)
            .unwrap_or_else(|_| panic!("{name}: missing {}", out_path.display()));
        let want_err = fs::read_to_string(&err_path).ok();
        let (out, want_out) = if src.contains("// golden: any order") {
            (sorted(&out), sorted(&want_out))
        } else {
            (out, want_out)
        };
        if out != want_out {
            failures.push(format!(
                "{name}: output differs\n--- want\n{want_out}--- got\n{out}"
            ));
        }
        let got_err = err.map(|e| format!("{e}\n"));
        if got_err != want_err {
            failures.push(format!(
                "{name}: error differs: want {want_err:?}, got {got_err:?}"
            ));
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n\n"));
}
