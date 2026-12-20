//! The library of the SQLite host: the standard library plus `db_`
//! functions. `main.rs` runs Spine programs with it; the tests use it too.

pub mod sqlite;

/// Spine's standard library and the SQLite functions.
pub fn library() -> spine::native::Library {
    let mut lib = spine_stdlib::library();
    sqlite::add(&mut lib);
    lib
}
