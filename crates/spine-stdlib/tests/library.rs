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

#[test]
fn collections() {
    assert_eq!(
        output(
            "list int xs = [3, 1, 2]; insert(xs, 3, 0); sort(xs); int last = pop(xs); reverse(xs); print(xs, last);"
        ),
        "[2, 1, 0] 3\n"
    );
    assert_eq!(
        output(
            "list (int, string) xs = [(2, \"b\"), (1, \"z\"), (2, \"a\")]; sort(xs); print(xs, min(xs), max(xs));"
        ),
        "[(1, \"z\"), (2, \"a\"), (2, \"b\")] (1, \"z\") (2, \"b\")\n"
    );
    assert_eq!(
        output(
            "list float none; list int xs = [1, 2, 3, 4]; print(sum(none), sum(xs), slice(xs, -3, -1), slice(xs, 9, 12));"
        ),
        "0.0 10 [2, 3] []\n"
    );
    // Floats sort by value, also inside tuples (they cannot be dict keys).
    assert_eq!(
        output(
            "list float fs = [2.5, -1.0, 4.25, 0.0]; sort(fs); list (float, int) ts = [(1.5, 1), (0.5, 2)]; sort(ts); print(fs, min(fs), max(fs), ts);"
        ),
        "[-1.0, 0.0, 2.5, 4.25] -1.0 4.25 [(0.5, 2), (1.5, 1)]\n"
    );
    assert_eq!(
        output(
            r#"dict string int d = {"b": 2, "a": 1}; print(get(d, "q", 7), keys(d), items(d));"#
        ),
        "7 [\"a\", \"b\"] [(\"a\", 1), (\"b\", 2)]\n"
    );
    // A failing in-place call leaves the variable as it was.
    assert_eq!(
        output(
            "list int xs = [1]; try { insert(xs, 5, 2); } catch (Error e) { print(e.area, xs); } list int no; try { pop(no); } catch (Error e) { print(e.msg, no); }"
        ),
        "list [1]\npop from an empty list []\n"
    );
    // A field or an element works as the variable too.
    assert_eq!(
        output(
            "(int, list int) t = (0, [2, 1]); sort(t.1); list list int ls = [[3, 2]]; sort(ls[0]); print(t, ls);"
        ),
        "(0, [1, 2]) [[2, 3]]\n"
    );
    assert!(compile_error("sort([2, 1]);").contains("changes this argument"));
    assert!(
        compile_error("list chan int cs; sort(cs);").contains("`sort` needs a list of numbers")
    );
    assert!(
        compile_error(r#"print(sum(["a"]));"#).contains("`sum` needs a list of ints or floats")
    );
}

#[test]
fn sync() {
    let body = r#"WaitGroup wg = wg_new(); Mutex m = mutex_new(); chan int c = chan(1); c <- 0;
    wg_wait(wg);
    for (int i = 0; i < 5; i = i + 1) { wg_add(wg, 1); spin bump(wg, m, c); }
    wg_wait(wg);
    print(<-c);
    try { unlock(m); } catch (Error e) { print(e.area); }"#;
    let src = format!(
        "func bump(wg WaitGroup, m Mutex, c chan int) {{ lock(m); int n = <-c; yield; c <- n + 1; unlock(m); wg_done(wg); return; }}\nfunc main() {{\n    {body}\n    return;\n}}\n"
    );
    let lib = spine_stdlib::library();
    let program = spine::compile_with(&src, &lib).unwrap();
    for workers in [1, 4] {
        let buf = Arc::new(Mutex::new(Vec::<u8>::new()));
        let out: spine::Output = buf.clone();
        let options = Options {
            workers,
            ..Options::default()
        };
        spine::interp::run_with(&program, &lib, out, &options).unwrap();
        assert_eq!(
            String::from_utf8(buf.lock().unwrap().clone()).unwrap(),
            "5\nsync\n"
        );
    }
}

/// A fresh folder for one test, as a string Spine can use.
fn scratch(name: &str) -> String {
    let dir = std::env::temp_dir().join(format!("spine-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.to_string_lossy().into_owned()
}

#[test]
fn files() {
    let dir = scratch("files");
    let body = format!(
        r#"string d = "{dir}";
    File f = fopen($"{{d}}/a.txt", "w");
    File same = f;
    fprintf(f, "%d %s\n", 7, "x");
    fputs("tail", same);
    print(f == same);
    fclose(f);
    try {{ fputs("late", same); }} catch (Error e) {{ print(e.msg); }}
    File r = fopen($"{{d}}/a.txt", "r");
    int n;
    string s;
    print(fscanf(r, "%d %s", &n, &s), n, s, fgets(r), fgets(r), fgets(r) == nil, feof(r));
    fclose(r);
    File rw = fopen($"{{d}}/a.txt", "r+");
    print((char) fgetc(rw));
    fputc('#', rw);
    fclose(rw);
    print(file_get_contents($"{{d}}/a.txt"));
    mkdir($"{{d}}/sub");
    file_put_contents($"{{d}}/sub/b.txt", "bb");
    print(scandir(d), filesize($"{{d}}/sub/b.txt"), is_dir($"{{d}}/sub"));
    try {{ rmdir($"{{d}}/sub"); }} catch (Error e) {{ print(e.area); }}
    try {{ File no = fopen($"{{d}}/none/x", "r"); }} catch (Error e) {{ print(e.area); }}"#
    );
    assert_eq!(
        output(&body),
        "true\nfputs: the file is closed\n2 7 x \n tail true true\n7\n7#x\ntail\n[\"a.txt\", \"sub\"] 2 true\nfile\nfile\n"
    );
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(compile_error("File f;").contains("a File has no zero value"));
    assert!(compile_error("File? f; print(f == nil);").is_empty());
    assert!(
        compile_error(r#"File f = fopen("x", "r"); fprintf(f, "%d", "s");"#)
            .contains("`fprintf`: `%d` (value 1) needs an int")
    );
}

#[test]
fn constants() {
    let src = r#"int SIZE = 3;
list int SQUARES = [SIZE * SIZE, SIZE + 1];
string LABEL = $"size {SIZE}";
float TAU = 2 * M_PI;

func area(r float) float {
    return M_PI * r * r;
}

func main() {
    print(SIZE, SQUARES, LABEL, TAU == M_PI * 2, area(1) == M_PI);
    print(EOF, RAND_MAX, CLOCKS_PER_SEC, M_E > 2.718);
    fprintf(stdout, "%s %d\n", "to stdout", SIZE);
    fputs("line\n", stdout);
    int N_MAX = 2;
    int c = fgetc(stdin);
    string word;
    fscanf(stdin, "%s", &word);
    print((char) c, word, N_MAX, fgetc(stdin) == EOF);
    return;
}
"#;
    let lib = spine_stdlib::library();
    let program = spine::compile_with(src, &lib).unwrap_or_else(|e| panic!("{e:?}"));
    let buf = Arc::new(Mutex::new(Vec::<u8>::new()));
    let out: spine::Output = buf.clone();
    let options = Options {
        workers: 1,
        input: Some(Arc::new(spine::input::Input::from_text("xyes"))),
        ..Options::default()
    };
    spine::interp::run_with(&program, &lib, out, &options).unwrap();
    assert_eq!(
        String::from_utf8(buf.lock().unwrap().clone()).unwrap(),
        "3 [9, 4] size 3 true true\n-1 32767 1000000 true\nto stdout 3\nline\nx yes 2 true\n"
    );
    let errors = |src: &str| match spine::compile_with(src, &lib) {
        Ok(_) => String::new(),
        Err(e) => e
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n"),
    };
    let main = |body: &str| format!("int SIZE = 1;\nfunc main() {{\n    {body}\n    return;\n}}\n");
    assert!(errors(&main("SIZE = 2;")).contains("`SIZE` is a constant: it cannot change"));
    assert!(errors(&main("int SIZE = 2;")).contains("constant for the whole program"));
    assert!(errors(&main("int LOCAL = 1; LOCAL = 2;")).contains("`LOCAL` is a constant"));
    assert!(errors(&main("stdout = stdin;")).contains("`stdout` is a constant"));
    assert!(errors(&main("int x = 0; recv(chan(1), SIZE);")).contains("`SIZE` is a constant"));
    assert!(errors("int EOF = 2;\nfunc main() { return; }").contains("`EOF` is a stdlib constant"));
    assert!(errors("int total = 2;\nfunc main() { return; }").contains("must be a constant"));
    assert!(
        errors("int AA = BB;\nint BB = 1;\nfunc main() { return; }")
            .contains("undeclared variable `BB`")
    );
    assert!(
        errors("struct HTTP { int x; }\nfunc main() { return; }")
            .contains("a struct name has a lowercase letter")
    );
}
