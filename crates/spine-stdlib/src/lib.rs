//! The standard library of Spine: about 20 functions per area, taken from
//! the C standard library first, with a few picks from PHP and Python
//! where C has nothing. Every function is always in scope; there is no
//! module system.
//!
//! ```
//! let lib = spine_stdlib::library();
//! let program = spine::compile_with("func main() { print(sqrt(16)); return; }", &lib);
//! assert!(program.is_ok());
//! ```
//!
//! A failing function throws the built-in `Error{area, msg}`, with the
//! area naming the part of the library (`"math"`, `"file"`, ...).

pub mod bridge;
mod collections;
mod encoding;
mod files;
mod http;
mod json;
mod log;
mod math;
mod net;
mod process;
mod scan;
mod stats;
mod stdio;
mod strings;
mod sync;
mod system;
mod template;
mod time;
mod tls;
mod ws;

use spine::native::Library;

/// The whole standard library.
pub fn library() -> Library {
    let mut lib = Library::new();
    stdio::add(&mut lib);
    strings::add(&mut lib);
    math::add(&mut lib);
    collections::add(&mut lib);
    files::add(&mut lib);
    system::add(&mut lib);
    sync::add(&mut lib);
    net::add(&mut lib);
    http::add(&mut lib);
    ws::add(&mut lib);
    json::add(&mut lib);
    template::add(&mut lib);
    log::add(&mut lib);
    time::add(&mut lib);
    encoding::add(&mut lib);
    stats::add(&mut lib);
    process::add(&mut lib);
    lib
}
