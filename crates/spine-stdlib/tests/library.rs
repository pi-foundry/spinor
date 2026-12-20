//! The string, system and time functions, and `$"..."` strings, as Spine
//! programs see them.

use std::sync::{Arc, Mutex};

use spine::{Options, RunError};

fn run(body: &str, args: &[&str]) -> (String, Result<(), RunError>) {
    let src = format!("func main() {{\n    {body}\n    return;\n}}\n");
    let lib = spine_stdlib::library();
    let program = spine::compile_with(&src, &lib).unwrap_or_else(|e| panic!("{e:?}"));
    let buf = Arc::new(Mutex::new(Vec::<u8>::new()));
    let out: spine::Output = buf.clone();
    let options = Options {
        workers: 1,
        args: args.iter().map(ToString::to_string).collect(),
        ..Options::default()
    };
    let result = spine::interp::run_with(&program, &lib, out, &options);
    let text = String::from_utf8(buf.lock().unwrap().clone()).unwrap();
    (text, result)
}

fn output(body: &str) -> String {
    let (text, result) = run(body, &[]);
    result.unwrap();
    text
}

fn compile_error(body: &str) -> String {
    let src = format!("func main() {{\n    {body}\n    return;\n}}\n");
    match spine::compile_with(&src, &spine_stdlib::library()) {
        Ok(_) => String::new(),
        Err(errors) => errors
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

#[test]
fn strings() {
    assert_eq!(
        output(
            r#"print(strlen("año"), strcmp("ab", "abc"), strchr("año", 'o'), strstr("abc", "x"));"#
        ),
        "3 -99 2 nil\n"
    );
    assert_eq!(
        output(
            r#"print(substr("Hello", -3, 2), substr("Hello", 1, -1), substr("Hello", 9, 1), toupper("señor"), tolower('Ñ'));"#
        ),
        "ll ell  SEÑOR ñ\n"
    );
    assert_eq!(
        output(
            r#"print(str_pad("7", -3, "0"), explode(",", "a,,b"), implode("+", ["1", "2"]), trim("\t x \n"));"#
        ),
        "007 [\"a\", \"\", \"b\"] 1+2 x\n"
    );
    assert!(compile_error("print(toupper(1));").contains("takes a char or a string, found an int"));
    let thrown = r#"try { explode("", "x"); } catch (Error e) { print(e.area, e.msg); }"#;
    assert_eq!(
        output(thrown),
        "string explode needs a separator that is not empty\n"
    );
}

#[test]
fn system() {
    assert_eq!(
        output(
            r#"print(atoi(" -12x"), atof("1e2!"), strtol("-z", 36), abs(-3)); int q, int r = div(-7, 2); print(q, r);"#
        ),
        "-12 100.0 -35 3\n-3 -1\n"
    );
    // The C standard's sample generator, seed 1.
    assert_eq!(
        output("print(rand(), rand(), rand()); srand(1); print(rand());"),
        "16838 5758 10113\n16838\n"
    );
    let (text, result) = run("print(argc(), argv());", &["prog", "x"]);
    result.unwrap();
    assert_eq!(text, "2 [\"prog\", \"x\"]\n");
    assert_eq!(output("print(argv());"), "[\"spine\"]\n");
}

#[test]
fn exit_ends_the_program_past_any_catch() {
    let (text, result) = run(
        r#"print("before"); try { exit(7); } catch (...) { print("caught"); } print("after");"#,
        &[],
    );
    assert_eq!(text, "before\n");
    assert!(matches!(result, Err(RunError::Exit { code: 7 })));
    let (_, result) = run("abort();", &[]);
    assert!(matches!(result, Err(RunError::Exit { code: 134 })));
}

#[test]
fn interpolation() {
    assert_eq!(
        output(
            r#"int n = 5; float x = 2.5; string s = "hi"; print($"<{s,-4}|{n,3}|{x:F3}|{n:D2}|{1234567:N0}|{{}}>");"#
        ),
        "<hi  |  5|2.500|05|1,234,567|{}>\n"
    );
    assert_eq!(
        output(r#"dict string int d = {"a": 1}; print($"{d["a"] + 1}-{$"{d}"}");"#),
        "2-{\"a\": 1}\n"
    );
    assert!(
        compile_error(r#"float x = 1.0; print($"{x:X}");"#)
            .contains("the format `X` needs an int, found a float")
    );
    assert!(compile_error(r#"print($"{1:Z}");"#).contains("unknown format `Z`"));
    assert!(compile_error(r#"print($"{nope}");"#).contains("undeclared variable `nope`"));
}
