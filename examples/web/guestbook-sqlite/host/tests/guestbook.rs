//! The SQLite host runs the guestbook's scripted test, and a `Db` frees
//! its connection and thread when the program is done with it.

use std::sync::{Arc, Mutex};

use spine::Options;

fn run(src: &str, args: Vec<String>) -> String {
    let lib = spine_sqlite_host::library();
    let program = spine::compile_with(src, &lib).unwrap_or_else(|e| panic!("{e:?}"));
    let buf = Arc::new(Mutex::new(Vec::<u8>::new()));
    let out: spine::Output = buf.clone();
    let mut options = Options {
        workers: 2,
        ..Options::default()
    };
    if !args.is_empty() {
        options.args = args;
    }
    let result = spine::interp::run_with(&program, &lib, out, &options);
    let text = String::from_utf8(buf.lock().unwrap().clone()).unwrap();
    if let Err(e) = result {
        panic!("{e}\n{text}");
    }
    text
}

/// Threads of this process named `spine-sqlite` (Linux only).
fn db_threads() -> usize {
    std::fs::read_dir("/proc/self/task")
        .map(|tasks| {
            tasks
                .filter_map(|t| std::fs::read_to_string(t.ok()?.path().join("comm")).ok())
                .filter(|name| name.trim() == "spine-sqlite")
                .count()
        })
        .unwrap_or(0)
}

#[test]
fn the_guestbook_check_passes() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../guestbook.spn");
    let src = std::fs::read_to_string(path).unwrap();
    let out = run(&src, vec![path.to_string(), "--check".to_string()]);
    assert_eq!(
        out,
        "sign: 303 303\nempty: 400\ndb error: true\nafter restart: 200 2 entries\n\
         Bo's text kept as text: true\nrows for Bo: 1\n"
    );
}

#[test]
fn a_db_closes_when_its_last_copy_is_gone() {
    let before = db_threads();
    let out = run(
        r#"
func use_once() int {
    Db db = db_open(":memory:");
    db_exec(db, "CREATE TABLE t (x INTEGER); INSERT INTO t VALUES (1), (2), (3);", []);
    return len(db_query(db, "SELECT x FROM t WHERE x >= ?", ["2"]));
}

func main() {
    print(use_once(), use_once());     // never closed by the program
    Db kept = db_open(":memory:");
    db_close(kept);
    try {
        db_exec(kept, "SELECT 1", []);
    } catch (Error e) {
        print(e.area, e.msg);
    }
    try {
        db_query(db_open(":memory:"), "SELECT * FROM nowhere", []);
    } catch (Error e) {
        print(e.area, e.msg);
    }
    return;
}
"#,
        Vec::new(),
    );
    assert_eq!(
        out,
        "2 2\ndb db_exec: :memory: is closed\ndb db_query: no such table: nowhere\n"
    );
    // Each thread ends once its handle is dropped; give them a moment.
    for _ in 0..100 {
        if db_threads() <= before {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("{} database threads still running", db_threads() - before);
}
