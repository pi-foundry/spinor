//! printf and scanf as Spine programs see them: the checks on literal
//! formats, `&` arguments, and reading from a given input.

use std::sync::{Arc, Mutex};

use spine::Options;
use spine::input::Input;

/// The compile errors of `body` placed inside `main`.
fn errors(body: &str) -> String {
    let src = format!("func main() {{\n    int n = 0;\n    {body}\n    return;\n}}\n");
    match spine::compile_with(&src, &spine_stdlib::library()) {
        Ok(_) => String::new(),
        Err(errors) => errors
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

/// The output of `body` inside `main`, reading `input`.
fn output(body: &str, input: &str) -> String {
    let src = format!("func main() {{\n    {body}\n    return;\n}}\n");
    let lib = spine_stdlib::library();
    let program = spine::compile_with(&src, &lib).unwrap_or_else(|e| panic!("{e:?}"));
    let buf = Arc::new(Mutex::new(Vec::<u8>::new()));
    let out: spine::Output = buf.clone();
    let options = Options {
        workers: 1,
        input: Some(Arc::new(Input::from_text(input))),
        ..Options::default()
    };
    spine::interp::run_with(&program, &lib, out, &options).unwrap();
    String::from_utf8(buf.lock().unwrap().clone()).unwrap()
}

#[test]
fn literal_formats_are_checked() {
    let cases = [
        (
            r#"printf("%d\n", "x");"#,
            "`%d` (value 1) needs an int, found a string",
        ),
        (
            r#"printf("%f\n", n);"#,
            "needs a float, found an int (convert it with `(float) ...`)",
        ),
        (
            r#"printf("%d %d\n", 1);"#,
            "the format takes 2 values, but 1 is given",
        ),
        (
            r#"printf("%d\n");"#,
            "the format takes 1 value, but 0 are given",
        ),
        (r#"printf("%*d\n", 5);"#, "the format takes 2 values"),
        (r#"printf("%q", 1);"#, "unknown conversion `%q`"),
        (r#"printf("%p", 1);"#, "Spine does not have"),
        (r#"string s = sprintf("50%");"#, "lone `%`"),
        (
            r#"scanf("%d", &n, &n);"#,
            "the format stores 1 value, but 2 are given",
        ),
        (
            r#"float f = 0.0; scanf("%d", &f);"#,
            "`%d` (variable 1) needs an int variable, found a float",
        ),
        (
            r#"scanf("%d", &(n + 1));"#,
            "must be a variable, a field or an element",
        ),
        (
            r#"sscanf("1", "%d %d", &n);"#,
            "the format stores 2 values, but 1 is given",
        ),
        ("print(&n);", "`&` only goes before a variable"),
    ];
    for (body, want) in cases {
        let got = errors(body);
        assert!(got.contains(want), "{body}\n  want: {want}\n  got: {got}");
    }
    // `&` is optional, as the plan says, so C lines paste unchanged.
    assert_eq!(errors(r#"scanf("%d", n);"#), "");
    assert!(errors(r#"scanf("%d", 5);"#).contains("must be a variable"));
    // A format made at run time is checked when it runs.
    assert_eq!(errors(r#"string f = "%d"; printf(f, "x");"#), "");
    // Correct calls pass.
    assert_eq!(
        errors(r#"printf("%d %c %.2f %s %%\n", n, 'x', 1.5, "s");"#),
        ""
    );
    assert_eq!(
        errors(r#"string s = ""; char c = 'a'; scanf("%s %c %3c", &s, &c, &s);"#),
        ""
    );
}

#[test]
fn programs_read_the_given_input() {
    let body = r#"int a = 0; int total = 0;
    while (scanf("%d", &a) == 1) { total = total + a; }
    printf("%d\n", total);
    int c = getchar();
    printf("%d\n", c);"#;
    assert_eq!(output(body, "1 2\n3 4"), "10\n-1\n");
    assert_eq!(
        output(r#"int c = getchar(); putchar((char) c); puts("!");"#, "xyz"),
        "x!\n"
    );
}

#[test]
fn runtime_formats_throw_errors() {
    let body = r#"string f = "%d";
    try { printf(f, "x"); } catch (Error e) { print(e.area, e.msg); }"#;
    assert_eq!(output(body, ""), "printf `%d` needs an int, got a string\n");
}
