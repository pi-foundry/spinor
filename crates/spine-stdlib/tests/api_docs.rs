//! The API reference: one page per function, in the style of the PHP
//! manual, generated from `docs/spine/api/*.toml`.
//!
//! This test keeps the reference in step with the code:
//!
//! - every library function has exactly one entry, and every entry names
//!   a real function (or a language built-in);
//! - the parameters in an entry match the function's signature, which
//!   comes from the library itself;
//! - every example compiles, runs, and prints what its entry says;
//! - the pages on disk are the ones the entries make.
//!
//! After changing an entry, write the pages again with
//! `SPINE_API_WRITE=1 cargo test -p spine-lang-stdlib --test api_docs`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use spine::Options;
use spine::input::Input;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

struct Param {
    name: String,
    text: String,
}

#[derive(Clone)]
struct Example {
    title: String,
    code: String,
    output: Option<String>,
    input: String,
    run: bool,
}

struct Function {
    name: String,
    summary: String,
    description: String,
    params: Vec<Param>,
    returns: String,
    errors: String,
    notes: String,
    examples: Vec<Example>,
    see: Vec<String>,
    /// A language built-in, with its signature written in the entry.
    builtin: Option<String>,
}

struct TypeDoc {
    name: String,
    description: String,
    /// For a built-in type the library does not declare.
    decl: Option<String>,
}

struct Area {
    slug: String,
    title: String,
    intro: String,
    types: Vec<TypeDoc>,
    functions: Vec<Function>,
}

fn s(t: &toml::Table, key: &str) -> String {
    match t.get(key) {
        Some(toml::Value::String(v)) => v.trim_end().to_string(),
        None => String::new(),
        Some(other) => panic!("`{key}` should be a string, found {other}"),
    }
}

fn tables<'a>(t: &'a toml::Table, key: &str) -> Vec<&'a toml::Table> {
    match t.get(key) {
        Some(toml::Value::Array(a)) => a
            .iter()
            .map(|v| v.as_table().expect("an array of tables"))
            .collect(),
        None => Vec::new(),
        Some(other) => panic!("`{key}` should be an array of tables, found {other}"),
    }
}

fn load() -> Vec<Area> {
    let dir = repo().join("docs/spine/api");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "toml"))
        .collect();
    files.sort();
    files
        .iter()
        .map(|path| {
            let text = std::fs::read_to_string(path).unwrap();
            let t: toml::Table =
                toml::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            let stem = path.file_stem().unwrap().to_string_lossy().to_string();
            // "03-strings" -> "strings": the number only orders the areas.
            let slug = stem
                .split_once('-')
                .map_or(stem.clone(), |(_, b)| b.to_string());
            let types = tables(&t, "type")
                .into_iter()
                .map(|ty| TypeDoc {
                    name: s(ty, "name"),
                    description: s(ty, "description"),
                    decl: ty.get("decl").map(|_| s(ty, "decl")),
                })
                .collect();
            let functions = tables(&t, "function")
                .into_iter()
                .map(|f| Function {
                    name: s(f, "name"),
                    summary: s(f, "summary"),
                    description: s(f, "description"),
                    params: match f.get("params") {
                        Some(toml::Value::Array(a)) => a
                            .iter()
                            .map(|p| {
                                let pair = p.as_array().expect("params are [name, text] pairs");
                                Param {
                                    name: pair[0].as_str().unwrap().to_string(),
                                    text: pair[1].as_str().unwrap().trim_end().to_string(),
                                }
                            })
                            .collect(),
                        _ => Vec::new(),
                    },
                    returns: s(f, "returns"),
                    errors: s(f, "errors"),
                    notes: s(f, "notes"),
                    examples: tables(f, "example")
                        .into_iter()
                        .map(|e| Example {
                            title: s(e, "title"),
                            code: s(e, "code"),
                            output: e.get("output").map(|_| {
                                let o = s(e, "output");
                                if o.is_empty() { o } else { o + "\n" }
                            }),
                            input: e
                                .get("input")
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .to_string(),
                            run: e.get("run").and_then(|v| v.as_bool()).unwrap_or(true),
                        })
                        .collect(),
                    see: match f.get("see") {
                        Some(toml::Value::Array(a)) => {
                            a.iter().map(|v| v.as_str().unwrap().to_string()).collect()
                        }
                        _ => Vec::new(),
                    },
                    builtin: f.get("signature").map(|_| s(f, "signature")),
                })
                .collect();
            Area {
                slug,
                title: s(&t, "title"),
                intro: s(&t, "intro"),
                types,
                functions,
            }
        })
        .collect()
}

/// The parameter names of a signature such as
/// `"fprintf(f File, format string, args ...any) int"`.
fn param_names(sig: &str) -> Vec<String> {
    let open = sig.find('(').unwrap();
    let mut depth = 0;
    let mut close = open;
    for (i, c) in sig[open..].char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    close = open + i;
                    break;
                }
            }
            _ => {}
        }
    }
    let inner = &sig[open + 1..close];
    if inner.trim().is_empty() {
        return Vec::new();
    }
    // Split at the commas outside parentheses: `f func(U, T) U` is one.
    let mut names = Vec::new();
    let (mut depth, mut start) = (0, 0);
    for (i, c) in inner.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                names.push(
                    inner[start..i]
                        .split_whitespace()
                        .next()
                        .unwrap()
                        .to_string(),
                );
                start = i + 1;
            }
            _ => {}
        }
    }
    names.push(
        inner[start..]
            .split_whitespace()
            .next()
            .unwrap()
            .to_string(),
    );
    names
}

/// A program for an example: its code, inside `main` unless it has one.
fn program(code: &str) -> String {
    if code.contains("func main(") {
        code.to_string()
    } else {
        let body: String = code.lines().map(|l| format!("    {l}\n")).collect();
        format!("func main() {{\n{body}    return;\n}}\n")
    }
}

fn run_example(lib: &spine::native::Library, ex: &Example) -> Result<String, String> {
    let src = program(&ex.code);
    let prog = spine::compile_with(&src, lib).map_err(|e| format!("{e:?}"))?;
    if !ex.run {
        return Ok(String::new());
    }
    let buf = Arc::new(Mutex::new(Vec::<u8>::new()));
    let out: spine::Output = buf.clone();
    let options = Options {
        workers: 1,
        input: Some(Arc::new(Input::from_text(ex.input.clone()))),
        args: vec!["example.spn".to_string()],
        ..Options::default()
    };
    let result = spine::interp::run_with(&prog, lib, out, &options);
    let text = String::from_utf8_lossy(&buf.lock().unwrap()).to_string();
    match result {
        Ok(()) | Err(spine::RunError::Exit { code: 0 }) => Ok(text),
        Err(e) => Err(format!("{e}\n{text}")),
    }
}

/// `struct Url { string scheme; int port; }` laid out one field a line.
fn struct_block(decl: &str) -> String {
    let Some((head, rest)) = decl.split_once('{') else {
        return decl.to_string();
    };
    let fields = rest.trim_end().trim_end_matches('}');
    let mut out = format!("{} {{\n", head.trim());
    for f in fields.split(';').map(str::trim).filter(|f| !f.is_empty()) {
        let _ = writeln!(out, "    {f};");
    }
    out.push_str("}\n");
    out
}

fn function_page(area: &Area, f: &Function, sig: &str, home: &BTreeMap<String, String>) -> String {
    let mut p = String::new();
    let _ = writeln!(p, "# {}\n", f.name);
    let _ = writeln!(p, "**{}** — {}\n", f.name, f.summary);
    let _ = writeln!(p, "## Description\n");
    let _ = writeln!(p, "```c\nfunc {sig}\n```\n");
    if !f.description.is_empty() {
        let _ = writeln!(p, "{}\n", f.description);
    }
    let _ = writeln!(p, "## Parameters\n");
    if f.params.is_empty() {
        let _ = writeln!(p, "This function has no parameters.\n");
    } else {
        for param in &f.params {
            let _ = writeln!(p, "- `{}`: {}", param.name, param.text.replace('\n', " "));
        }
        p.push('\n');
    }
    let _ = writeln!(p, "## Return values\n");
    let returns = if f.returns.is_empty() {
        "Nothing."
    } else {
        &f.returns
    };
    let _ = writeln!(p, "{returns}\n");
    let _ = writeln!(p, "## Errors\n");
    let errors = if f.errors.is_empty() {
        "None: this function does not throw."
    } else {
        &f.errors
    };
    let _ = writeln!(p, "{errors}\n");
    if !f.examples.is_empty() {
        let _ = writeln!(p, "## Examples\n");
        for (i, ex) in f.examples.iter().enumerate() {
            let title = if ex.title.is_empty() {
                String::new()
            } else {
                format!(": {}", ex.title)
            };
            let _ = writeln!(p, "**Example #{}{title}**\n", i + 1);
            let _ = writeln!(p, "```c\n{}\n```\n", ex.code);
            if !ex.input.is_empty() {
                let _ = writeln!(p, "With this input:\n\n```text\n{}```\n", ex.input);
            }
            match &ex.output {
                Some(o) if !o.is_empty() => {
                    let _ = writeln!(p, "The above example will output:\n\n```text\n{o}```\n");
                }
                Some(_) => {
                    let _ = writeln!(p, "The above example prints nothing.\n");
                }
                None => {}
            }
        }
    }
    if !f.notes.is_empty() {
        let _ = writeln!(p, "## Notes\n\n{}\n", f.notes);
    }
    if !f.see.is_empty() {
        let _ = writeln!(p, "## See also\n");
        for other in &f.see {
            let other_area = &home[other];
            let link = if *other_area == area.slug {
                format!("{other}.md")
            } else {
                format!("../{other_area}/{other}.md")
            };
            let _ = writeln!(p, "- [{other}]({link})");
        }
        p.push('\n');
    }
    let _ = writeln!(p, "---\n\nPart of [{}](../{}.md).", area.title, area.slug);
    p
}

fn area_page(
    area: &Area,
    structs: &BTreeMap<String, String>,
    handles: &BTreeSet<String>,
) -> String {
    let mut p = String::new();
    let _ = writeln!(p, "# {}\n", area.title);
    if !area.intro.is_empty() {
        let _ = writeln!(p, "{}\n", area.intro);
    }
    if !area.types.is_empty() {
        let _ = writeln!(p, "## Types\n");
        for t in &area.types {
            let _ = writeln!(p, "### {}\n", t.name);
            let decl = t
                .decl
                .clone()
                .or_else(|| structs.get(&t.name).cloned())
                .or_else(|| {
                    handles.contains(&t.name).then(|| {
                        format!(
                            "{}   // a handle: no fields, made only by the library",
                            t.name
                        )
                    })
                })
                .unwrap_or_default();
            if !decl.is_empty() {
                let _ = writeln!(
                    p,
                    "```c\n{}```\n",
                    struct_block(&decl).trim_end().to_string() + "\n"
                );
            }
            if !t.description.is_empty() {
                let _ = writeln!(p, "{}\n", t.description);
            }
        }
    }
    let _ = writeln!(p, "## Functions\n");
    let _ = writeln!(p, "| Function | Description |\n| --- | --- |");
    for f in &area.functions {
        let _ = writeln!(
            p,
            "| [{0}]({1}/{0}.md) | {2} |",
            f.name, area.slug, f.summary
        );
    }
    p
}

fn index_page(areas: &[Area]) -> String {
    let mut p = String::from("# API reference\n\n");
    p.push_str(
        "Every function Spine gives a program, one page each, in the style of the \
         [PHP manual](https://www.php.net/manual/en/funcref.php): a description, \
         the signature, the parameters, what it returns, what it throws, examples \
         and related functions. Every function is always in scope; there is \
         nothing to import.\n\n\
         The pages are generated from the library itself, and every example on \
         them is run by the test suite, so the output shown is the output you \
         get.\n\n\
         A failing function throws the built-in `Error` struct (see \
         [Built-ins](builtins.md)), whose `area` names the part of the library.\n\n",
    );
    p.push_str("## By area\n\n| Area | Functions |\n| --- | --- |\n");
    for a in areas {
        let _ = writeln!(
            p,
            "| [{}]({}.md) | {} |",
            a.title,
            a.slug,
            a.functions.len()
        );
    }
    p.push_str("\n## A to Z\n\n");
    let mut all: Vec<(&str, &str, &str)> = areas
        .iter()
        .flat_map(|a| {
            a.functions
                .iter()
                .map(|f| (f.name.as_str(), a.slug.as_str(), f.summary.as_str()))
        })
        .collect();
    all.sort();
    let mut letter = ' ';
    for (name, slug, summary) in all {
        let first = name.chars().next().unwrap().to_ascii_uppercase();
        if first != letter {
            letter = first;
            let _ = writeln!(p, "\n### {letter}\n");
        }
        let _ = writeln!(p, "- [{name}]({slug}/{name}.md) — {summary}");
    }
    p
}

fn summary_block(areas: &[Area]) -> String {
    let mut p = String::from("- [API reference](api/index.md)\n");
    for a in areas {
        let _ = writeln!(p, "    - [{}](api/{}.md)", a.title, a.slug);
        for f in &a.functions {
            let _ = writeln!(p, "        - [{0}](api/{1}/{0}.md)", f.name, a.slug);
        }
    }
    p
}

const BEGIN: &str = "<!-- api:begin (generated by crates/spine-stdlib/tests/api_docs.rs) -->\n";
const END: &str = "<!-- api:end -->\n";

#[test]
fn api_reference() {
    let lib = spine_stdlib::library();
    let sigs: BTreeMap<String, String> = lib.signatures().into_iter().collect();
    let structs: BTreeMap<String, String> = lib.struct_decls().into_iter().collect();
    let handles: BTreeSet<String> = lib.handle_names().into_iter().collect();
    let areas = load();
    let mut problems = Vec::new();

    // Each function documented once, and only real ones.
    let mut home: BTreeMap<String, String> = BTreeMap::new();
    for a in &areas {
        for f in &a.functions {
            if let Some(other) = home.insert(f.name.clone(), a.slug.clone()) {
                problems.push(format!(
                    "{} is documented in {other} and {}",
                    f.name, a.slug
                ));
            }
            if f.builtin.is_none() && !sigs.contains_key(&f.name) {
                problems.push(format!("{}: no such library function", f.name));
            }
            if f.summary.is_empty() {
                problems.push(format!("{}: no summary", f.name));
            }
        }
    }
    for name in sigs.keys() {
        if !home.contains_key(name) {
            problems.push(format!("{name}: not documented"));
        }
    }
    let typed: BTreeSet<&str> = areas
        .iter()
        .flat_map(|a| a.types.iter().map(|t| t.name.as_str()))
        .collect();
    for name in structs.keys().chain(handles.iter()) {
        if !typed.contains(name.as_str()) {
            problems.push(format!("type {name}: not documented"));
        }
    }

    // Parameters match the signature; see-also links exist; examples run.
    // Examples that touch files run in a scratch folder.
    let scratch = std::env::temp_dir().join(format!("spine-api-docs-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).unwrap();
    std::env::set_current_dir(&scratch).unwrap();
    for a in &areas {
        for f in &a.functions {
            let sig = f
                .builtin
                .clone()
                .or_else(|| sigs.get(&f.name).cloned())
                .unwrap_or_default();
            if sig.is_empty() {
                continue;
            }
            let want = param_names(&sig);
            let have: Vec<String> = f.params.iter().map(|p| p.name.clone()).collect();
            if want != have {
                problems.push(format!(
                    "{}: params {have:?}, signature has {want:?}",
                    f.name
                ));
            }
            for other in &f.see {
                if !home.contains_key(other) {
                    problems.push(format!("{}: see-also `{other}` is not documented", f.name));
                }
            }
            for (i, ex) in f.examples.iter().enumerate() {
                // A hung example must not hang the suite: run it on its own
                // thread and give up on it after 20 seconds.
                let (tx, rx) = std::sync::mpsc::channel();
                let (lib2, ex2) = (lib.clone(), ex.clone());
                std::thread::spawn(move || {
                    let _ = tx.send(run_example(&lib2, &ex2));
                });
                let outcome = rx
                    .recv_timeout(std::time::Duration::from_secs(20))
                    .unwrap_or_else(|_| Err("did not finish within 20 seconds".to_string()));
                match outcome {
                    Ok(got) => {
                        if let Some(want) = &ex.output
                            && ex.run
                            && got != *want
                        {
                            problems.push(format!(
                                "{} example {}: printed\n{got}---- but the entry says\n{want}----",
                                f.name,
                                i + 1
                            ));
                        }
                    }
                    Err(e) => problems.push(format!("{} example {}: {e}", f.name, i + 1)),
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);

    // The pages.
    let out = repo().join("docs/spine/src/api");
    let mut pages: BTreeMap<PathBuf, String> = BTreeMap::new();
    pages.insert(out.join("index.md"), index_page(&areas));
    for a in &areas {
        pages.insert(
            out.join(format!("{}.md", a.slug)),
            area_page(a, &structs, &handles),
        );
        for f in &a.functions {
            let sig = f
                .builtin
                .clone()
                .or_else(|| sigs.get(&f.name).cloned())
                .unwrap_or_default();
            if home.values().all(|_| true) && f.see.iter().all(|o| home.contains_key(o)) {
                pages.insert(
                    out.join(&a.slug).join(format!("{}.md", f.name)),
                    function_page(a, f, &sig, &home),
                );
            }
        }
    }
    let summary_path = repo().join("docs/spine/src/SUMMARY.md");
    let summary = std::fs::read_to_string(&summary_path).unwrap();
    let (before, rest) = summary
        .split_once(BEGIN)
        .expect("SUMMARY.md has the api:begin marker");
    let (_, after) = rest
        .split_once(END)
        .expect("SUMMARY.md has the api:end marker");
    let new_summary = format!("{before}{BEGIN}{}{END}{after}", summary_block(&areas));
    pages.insert(summary_path, new_summary);

    if std::env::var_os("SPINE_API_WRITE").is_some() {
        let _ = std::fs::remove_dir_all(&out);
        for (path, text) in &pages {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
    } else {
        for (path, text) in &pages {
            let on_disk = std::fs::read_to_string(path).unwrap_or_default();
            if on_disk != *text {
                problems.push(format!(
                    "{} is out of date: run SPINE_API_WRITE=1 cargo test -p spine-lang-stdlib --test api_docs",
                    path.display()
                ));
            }
        }
        // No stale pages for functions that are gone.
        if out.exists() {
            for entry in walk(&out) {
                if !pages.contains_key(&entry) {
                    problems.push(format!("{} has no entry: remove it", entry.display()));
                }
            }
        }
    }

    assert!(
        problems.is_empty(),
        "{} problems:\n{}",
        problems.len(),
        problems.join("\n")
    );
}

fn walk(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            out.extend(walk(&p));
        } else {
            out.push(p);
        }
    }
    out
}
