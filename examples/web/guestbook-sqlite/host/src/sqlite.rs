//! SQLite for Spine programs: a `Db` handle and four functions.
//!
//! ```c
//! Db db = db_open("guestbook.db");
//! db_exec(db, "INSERT INTO entries (name, message) VALUES (?, ?)", [name, message]);
//! list dict string string rows = db_query(db, "SELECT * FROM entries WHERE id > ?", ["10"]);
//! db_close(db);
//! ```
//!
//! How the binding is built, as a pattern for other crates:
//!
//! - **Values in and out.** Parameters arrive as a `list string` and are
//!   bound as SQL parameters (never pasted into the SQL), so a name like
//!   `'); DROP TABLE` stays a name. A string that looks like a whole
//!   number is bound as an integer, so `id = ?` works on integer columns.
//!   Rows come back as dicts of column name to text (`NULL` is `""`).
//! - **Blocking.** SQLite calls block. Each `Db` owns one thread that holds
//!   the connection (a `rusqlite::Connection` must not be used from two
//!   threads at once). A call sends the work to that thread and parks the
//!   spin on a spinor channel until the answer comes, holding an
//!   `outside_work` guard so spinor knows a wake-up is coming. The worker
//!   threads keep running other spins meanwhile.
//! - **Errors.** SQLite errors become `Error{area: "db", ...}`, which the
//!   program can catch. A panic in this code is caught by the
//!   interpreter and becomes an `Error` with area `"native"`; no Rust
//!   panic crosses into SQLite's C code or back.
//! - **Lifetime.** The connection closes when the program calls
//!   `db_close`, or when the last copy of the handle is gone (Rust's
//!   `Drop`), whichever comes first. Calls on a closed `Db` throw.

use std::sync::Arc;
use std::sync::Mutex;
use std::sync::mpsc::{self, Sender};
use std::thread;

use rusqlite::{Connection, params_from_iter, types::Value as SqlValue};
use spine::native::{Ctx, Library, NativeError};
use spine::value::{Handle, Key, Value};
use spinor::Chan;

type Result = std::result::Result<Value, NativeError>;

fn fail(msg: impl Into<String>) -> NativeError {
    NativeError::new("db", msg)
}

/// A job for a database thread, with the channel for its answer.
type Job = Box<dyn FnOnce(&mut Connection) + Send>;

/// What a `Db` handle holds: the way to its thread, until closed.
struct Db {
    jobs: Mutex<Option<Sender<Job>>>,
    path: String,
}

impl Db {
    /// Run `f` on the database thread and wait for its result, parking
    /// only the current spin.
    fn run<T: Send + 'static>(
        &self,
        name: &str,
        f: impl FnOnce(&mut Connection) -> rusqlite::Result<T> + Send + 'static,
    ) -> std::result::Result<T, NativeError> {
        let jobs = self.jobs.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let Some(jobs) = jobs else {
            return Err(fail(format!("{name}: {} is closed", self.path)));
        };
        let answer: Chan<rusqlite::Result<T>> = Chan::new(1);
        let reply = answer.clone();
        let guard = spinor::outside_work();
        let job: Job = Box::new(move |conn| {
            // Buffered, so this never waits; sent before the guard goes.
            let _ = reply.send(f(conn));
            drop(guard);
        });
        if jobs.send(job).is_err() {
            return Err(fail(format!("{name}: {} is closed", self.path)));
        }
        answer
            .recv()
            .ok_or_else(|| fail(format!("{name}: the database thread stopped")))?
            .map_err(|e| fail(format!("{name}: {e}")))
    }
}

fn text(v: &Value) -> &str {
    match v {
        Value::Str(s) => s,
        other => unreachable!("expected a string, got a {}", other.type_name()),
    }
}

fn db(v: &Value) -> &Db {
    match v {
        Value::Handle(h) => h.get::<Db>().expect("a Db handle holds a Db"),
        other => unreachable!("expected a Db, got a {}", other.type_name()),
    }
}

/// The parameters of a call, as SQL values.
fn sql_params(v: &Value) -> Vec<SqlValue> {
    let Value::List(items) = v else {
        unreachable!("expected a list string")
    };
    items
        .iter()
        .map(|item| {
            let s = item.to_string();
            match s.parse::<i64>() {
                Ok(n) if n.to_string() == s => SqlValue::Integer(n),
                _ => SqlValue::Text(s),
            }
        })
        .collect()
}

fn db_open(_: &mut Ctx, args: Vec<Value>) -> Result {
    let path = text(&args[0]).to_string();
    let conn = Connection::open(&path).map_err(|e| fail(format!("cannot open {path}: {e}")))?;
    let (tx, rx) = mpsc::channel::<Job>();
    thread::Builder::new()
        .name("spine-sqlite".into())
        .spawn(move || {
            let mut conn = conn;
            // Ends when every sender is gone: db_close, or the last copy
            // of the handle dropped. The connection closes with it.
            for job in rx {
                job(&mut conn);
            }
        })
        .map_err(|e| fail(format!("cannot start a thread for {path}: {e}")))?;
    Ok(Value::Handle(Handle::new(
        "Db",
        Db {
            jobs: Mutex::new(Some(tx)),
            path,
        },
    )))
}

fn db_exec(_: &mut Ctx, args: Vec<Value>) -> Result {
    let sql = text(&args[1]).to_string();
    let params = sql_params(&args[2]);
    let changed = db(&args[0]).run("db_exec", move |conn| {
        if params.is_empty() {
            // Several statements at once, such as a schema.
            conn.execute_batch(&sql)?;
            Ok(conn.changes() as i64)
        } else {
            Ok(conn.execute(&sql, params_from_iter(params))? as i64)
        }
    })?;
    Ok(Value::Int(changed))
}

fn db_query(_: &mut Ctx, args: Vec<Value>) -> Result {
    let sql = text(&args[1]).to_string();
    let params = sql_params(&args[2]);
    let rows = db(&args[0]).run("db_query", move |conn| {
        let mut stmt = conn.prepare(&sql)?;
        let names: Vec<String> = stmt.column_names().map(|n| n.to_string()).collect();
        let mut rows = stmt.query(params_from_iter(params))?;
        let mut out = Vec::new();
        while let Some(row) = rows.next()? {
            let mut cols = Vec::with_capacity(names.len());
            for (i, name) in names.iter().enumerate() {
                let value: SqlValue = row.get(i)?;
                let text = match value {
                    SqlValue::Null => String::new(),
                    SqlValue::Integer(n) => n.to_string(),
                    SqlValue::Real(x) => x.to_string(),
                    SqlValue::Text(s) => s,
                    SqlValue::Blob(b) => String::from_utf8_lossy(&b).into_owned(),
                };
                cols.push((name.clone(), text));
            }
            out.push(cols);
        }
        Ok(out)
    })?;
    // Spine values are made here, on the spin, not on the database thread.
    let rows = rows
        .into_iter()
        .map(|cols| {
            Value::Dict(Arc::new(
                cols.into_iter()
                    .map(|(k, v)| (Key(Value::Str(k.into())), Value::Str(v.into())))
                    .collect(),
            ))
        })
        .collect();
    Ok(Value::List(Arc::new(rows)))
}

fn db_last_id(_: &mut Ctx, args: Vec<Value>) -> Result {
    let id = db(&args[0]).run("db_last_id", |conn| Ok(conn.last_insert_rowid()))?;
    Ok(Value::Int(id))
}

fn db_close(_: &mut Ctx, args: Vec<Value>) -> Result {
    // Dropping the sender ends the thread after the jobs already queued.
    db(&args[0])
        .jobs
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take();
    Ok(Value::Bool(false))
}

pub fn add(lib: &mut Library) {
    lib.handle("Db")
        .func("db_open(path string) Db", db_open)
        .func(
            "db_exec(db Db, sql string, params list string) int",
            db_exec,
        )
        .func(
            "db_query(db Db, sql string, params list string) list dict string string",
            db_query,
        )
        .func("db_last_id(db Db) int", db_last_id)
        .func("db_close(db Db)", db_close);
}
