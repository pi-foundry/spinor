//! Files: C's `FILE` functions on a `File` handle (`fopen`, `fprintf`,
//! `fscanf`, `fgets` and the rest), and PHP's whole-file and folder
//! functions (`file_get_contents`, `scandir` and the rest). Each throws an
//! `Error` with area `"file"` when the system refuses, so
//! `string data = file_get_contents(p);` needs no check.
//!
//! A `File` buffers like C's stdio: reads and writes on one open file stay
//! in order, and buffered output is written out by `fflush`, `fclose`, or
//! when the program ends. A read or write waits on the disk while holding
//! its worker thread, which is fine for toy programs.

use std::collections::VecDeque;
use std::fs::{self, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

use spine::format;
use spine::input::CharSource;
use spine::native::{ArgInfo, Ctx, Library, NativeError};
use spine::value::{Handle, Value};

use crate::scan;
use crate::stdio::{check_printf, check_scanf};

type Result = std::result::Result<Value, NativeError>;

fn fail(msg: impl Into<String>) -> NativeError {
    NativeError::new("file", msg)
}

fn text(v: &Value) -> &str {
    match v {
        Value::Str(s) => s,
        other => unreachable!("expected a string, got a {}", other.type_name()),
    }
}

/// What a `File` handle holds: the open file, or nothing once closed.
pub(crate) struct OpenFile {
    io: Mutex<Option<Target>>,
}

/// Where a `File` reads and writes. The standard streams go through the
/// run's own input and output, so tests can capture them.
pub(crate) enum Target {
    Disk(DiskFile),
    Stdin,
    Stdout,
    Stderr,
}

impl OpenFile {
    pub(crate) fn handle(target: Target) -> Value {
        Value::Handle(Handle::new(
            "File",
            OpenFile {
                io: Mutex::new(Some(target)),
            },
        ))
    }

    fn lock(&self) -> MutexGuard<'_, Option<Target>> {
        self.io.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// The open target of a `File` argument, or the error for a closed one.
fn open<'a>(
    v: &'a Value,
    name: &str,
) -> std::result::Result<MutexGuard<'a, Option<Target>>, NativeError> {
    let Value::Handle(h) = v else {
        unreachable!("{name} takes a File, got a {}", v.type_name())
    };
    let file = h
        .get::<OpenFile>()
        .expect("a File handle holds an OpenFile");
    let guard = file.lock();
    if guard.is_none() {
        return Err(fail(format!("{name}: the file is closed")));
    }
    Ok(guard)
}

/// A file on disk with C-style buffers: bytes read ahead, and bytes
/// waiting to be written.
pub(crate) struct DiskFile {
    file: fs::File,
    path: String,
    readable: bool,
    writable: bool,
    ahead: VecDeque<u8>,
    pending: Vec<u8>,
    eof: bool,
}

impl DiskFile {
    /// Write out the bytes waiting to be written.
    fn flush(&mut self) -> std::io::Result<()> {
        if !self.pending.is_empty() {
            let bytes = std::mem::take(&mut self.pending);
            self.file.write_all(&bytes)?;
        }
        Ok(())
    }

    fn write(&mut self, bytes: &[u8]) -> std::result::Result<(), NativeError> {
        if !self.writable {
            return Err(fail(format!("{} is open for reading only", self.path)));
        }
        // Bytes read ahead were never seen by the program: move back over
        // them, so the write lands where the program thinks it is.
        if !self.ahead.is_empty() {
            let back = -(self.ahead.len() as i64);
            self.ahead.clear();
            self.file
                .seek(SeekFrom::Current(back))
                .map_err(|e| fail(format!("cannot write {}: {e}", self.path)))?;
        }
        self.pending.extend_from_slice(bytes);
        if self.pending.len() >= 8192 {
            self.flush()
                .map_err(|e| fail(format!("cannot write {}: {e}", self.path)))?;
        }
        Ok(())
    }

    /// Make sure at least `n` bytes are read ahead, unless the file ends.
    fn fill(&mut self, n: usize) {
        if !self.readable {
            return;
        }
        if !self.pending.is_empty() && self.flush().is_err() {
            return;
        }
        let mut chunk = [0u8; 8192];
        while self.ahead.len() < n {
            match self.file.read(&mut chunk) {
                Ok(0) | Err(_) => return,
                Ok(got) => self.ahead.extend(&chunk[..got]),
            }
        }
    }

    /// The next character and its length in bytes, without taking it.
    fn decode(&mut self) -> Option<(char, usize)> {
        self.fill(1);
        let first = *self.ahead.front()?;
        let len = match first {
            0x00..=0x7f => return Some((char::from(first), 1)),
            0xc0..=0xdf => 2,
            0xe0..=0xef => 3,
            0xf0..=0xf7 => 4,
            _ => return Some((char::REPLACEMENT_CHARACTER, 1)),
        };
        self.fill(len);
        let bytes: Vec<u8> = self.ahead.iter().take(len).copied().collect();
        match std::str::from_utf8(&bytes) {
            Ok(s) => s.chars().next().map(|c| (c, len)),
            Err(_) => Some((char::REPLACEMENT_CHARACTER, 1)),
        }
    }
}

impl CharSource for DiskFile {
    fn peek(&mut self) -> Option<char> {
        let c = self.decode().map(|(c, _)| c);
        if c.is_none() {
            self.eof = true;
        }
        c
    }

    fn next_char(&mut self) -> Option<char> {
        match self.decode() {
            Some((c, len)) => {
                self.ahead.drain(..len);
                Some(c)
            }
            None => {
                self.eof = true;
                None
            }
        }
    }
}

impl Drop for DiskFile {
    fn drop(&mut self) {
        let _ = self.flush();
    }
}

/// Write `text` to a `File`.
fn write_file(
    ctx: &Ctx,
    file: &Value,
    name: &str,
    text: &str,
) -> std::result::Result<(), NativeError> {
    let mut guard = open(file, name)?;
    match guard.as_mut().expect("checked open") {
        Target::Disk(d) => d.write(text.as_bytes()),
        Target::Stdout => {
            let mut out = ctx.out().lock().unwrap_or_else(|e| e.into_inner());
            out.write_all(text.as_bytes())
                .and_then(|_| out.flush())
                .map_err(|e| fail(format!("cannot write output: {e}")))
        }
        Target::Stderr => {
            let mut err = std::io::stderr();
            err.write_all(text.as_bytes())
                .map_err(|e| fail(format!("cannot write to stderr: {e}")))
        }
        Target::Stdin => Err(fail(format!("{name}: stdin is for reading"))),
    }
}

/// Run `read` on the characters of a `File`.
fn read_file<R>(
    ctx: &Ctx,
    file: &Value,
    name: &str,
    read: impl FnOnce(&mut dyn CharSource) -> R,
) -> std::result::Result<R, NativeError> {
    let mut guard = open(file, name)?;
    match guard.as_mut().expect("checked open") {
        Target::Disk(d) => {
            if !d.readable {
                return Err(fail(format!("{name}: {} is open for writing only", d.path)));
            }
            Ok(read(d))
        }
        Target::Stdin => {
            let mut input = ctx.input().lock();
            Ok(read(&mut *input))
        }
        Target::Stdout | Target::Stderr => Err(fail(format!("{name}: this stream is for writing"))),
    }
}

// The C functions on files.

/// `fopen(path, mode)`: `"r"`, `"w"` or `"a"`, each with an optional `+`
/// (and `b`, which changes nothing).
fn fopen(_: &mut Ctx, args: Vec<Value>) -> Result {
    let (path, mode) = (text(&args[0]), text(&args[1]));
    let plain: String = mode.chars().filter(|c| *c != 'b').collect();
    let mut options = OpenOptions::new();
    let (readable, writable) = match plain.as_str() {
        "r" => (true, false),
        "w" => (false, true),
        "a" => (false, true),
        "r+" => (true, true),
        "w+" | "a+" => (true, true),
        _ => {
            return Err(fail(format!(
                "fopen: unknown mode {mode:?} (use \"r\", \"w\" or \"a\", with an optional \"+\")"
            )));
        }
    };
    match plain.as_str() {
        "r" => options.read(true),
        "r+" => options.read(true).write(true),
        "w" => options.write(true).create(true).truncate(true),
        "w+" => options.read(true).write(true).create(true).truncate(true),
        "a" => options.append(true).create(true),
        _ => options.read(true).append(true).create(true),
    };
    let file = options
        .open(path)
        .map_err(|e| fail(format!("cannot open {path}: {e}")))?;
    Ok(OpenFile::handle(Target::Disk(DiskFile {
        file,
        path: path.to_string(),
        readable,
        writable,
        ahead: VecDeque::new(),
        pending: Vec::new(),
        eof: false,
    })))
}

fn fclose(_: &mut Ctx, args: Vec<Value>) -> Result {
    let mut guard = open(&args[0], "fclose")?;
    if let Some(Target::Disk(mut d)) = guard.take() {
        d.flush()
            .map_err(|e| fail(format!("cannot write {}: {e}", d.path)))?;
    }
    Ok(Value::Nil)
}

fn fflush(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    let mut guard = open(&args[0], "fflush")?;
    match guard.as_mut().expect("checked open") {
        Target::Disk(d) => d
            .flush()
            .map_err(|e| fail(format!("cannot write {}: {e}", d.path)))?,
        Target::Stdout => {
            let _ = ctx.out().lock().unwrap_or_else(|e| e.into_inner()).flush();
        }
        Target::Stderr | Target::Stdin => {}
    }
    Ok(Value::Nil)
}

fn feof(_: &mut Ctx, args: Vec<Value>) -> Result {
    let guard = open(&args[0], "feof")?;
    Ok(Value::Bool(match guard.as_ref().expect("checked open") {
        Target::Disk(d) => d.eof,
        _ => false,
    }))
}

fn fprintf(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    let out =
        format::sprintf(text(&args[1]), &args[2..]).map_err(|e| NativeError::new("printf", e))?;
    write_file(ctx, &args[0], "fprintf", &out)?;
    Ok(Value::Int(out.len() as i64))
}

fn fputs(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    let s = text(&args[0]);
    write_file(ctx, &args[1], "fputs", s)?;
    Ok(Value::Int(s.len() as i64))
}

fn fputc(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    let Value::Char(c) = args[0] else {
        unreachable!("fputc takes a char")
    };
    write_file(ctx, &args[1], "fputc", &c.to_string())?;
    Ok(Value::Int(i64::from(u32::from(c))))
}

fn fgetc(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    let c = read_file(ctx, &args[0], "fgetc", |src| src.next_char())?;
    Ok(Value::Int(c.map_or(-1, |c| i64::from(u32::from(c)))))
}

/// `fgets(f)`: the next line with its newline, or `nil` at the end.
fn fgets(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    let line = read_file(ctx, &args[0], "fgets", |src| {
        let mut line = String::new();
        while let Some(c) = src.next_char() {
            line.push(c);
            if c == '\n' {
                break;
            }
        }
        line
    })?;
    Ok(if line.is_empty() {
        Value::Nil
    } else {
        Value::Str(line.into())
    })
}

fn fscanf(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    let result = read_file(ctx, &args[0], "fscanf", |src| {
        scan::scan(src, text(&args[1]), &args[2..])
    })?;
    let (count, stores) = result.map_err(|e| NativeError::new("scanf", e))?;
    for (i, value) in stores.into_iter().enumerate() {
        if let Some(value) = value {
            ctx.store(i + 2, value);
        }
    }
    Ok(Value::Int(count))
}

/// `remove(path)`: a file, or an empty folder, as in C.
fn remove(_: &mut Ctx, args: Vec<Value>) -> Result {
    let path = text(&args[0]);
    let result = if Path::new(path).is_dir() {
        fs::remove_dir(path)
    } else {
        fs::remove_file(path)
    };
    result.map_err(|e| fail(format!("cannot remove {path}: {e}")))?;
    Ok(Value::Nil)
}

fn rename(_: &mut Ctx, args: Vec<Value>) -> Result {
    let (from, to) = (text(&args[0]), text(&args[1]));
    fs::rename(from, to).map_err(|e| fail(format!("cannot rename {from} to {to}: {e}")))?;
    Ok(Value::Nil)
}

fn fprintf_check(args: &[ArgInfo]) -> std::result::Result<(), String> {
    check_printf("fprintf", args, 1)
}

fn fscanf_check(args: &[ArgInfo]) -> std::result::Result<(), String> {
    check_scanf("fscanf", args, 1)
}

// PHP's whole-file and folder functions.

fn file_get_contents(_: &mut Ctx, args: Vec<Value>) -> Result {
    let path = text(&args[0]);
    let bytes = fs::read(path).map_err(|e| fail(format!("cannot read {path}: {e}")))?;
    Ok(Value::Str(String::from_utf8_lossy(&bytes).as_ref().into()))
}

fn file_put_contents(_: &mut Ctx, args: Vec<Value>) -> Result {
    let (path, data) = (text(&args[0]), text(&args[1]));
    fs::write(path, data).map_err(|e| fail(format!("cannot write {path}: {e}")))?;
    Ok(Value::Int(data.len() as i64))
}

fn file_exists(_: &mut Ctx, args: Vec<Value>) -> Result {
    Ok(Value::Bool(Path::new(text(&args[0])).exists()))
}

fn is_file(_: &mut Ctx, args: Vec<Value>) -> Result {
    Ok(Value::Bool(Path::new(text(&args[0])).is_file()))
}

fn is_dir(_: &mut Ctx, args: Vec<Value>) -> Result {
    Ok(Value::Bool(Path::new(text(&args[0])).is_dir()))
}

fn filesize(_: &mut Ctx, args: Vec<Value>) -> Result {
    let path = text(&args[0]);
    let meta = fs::metadata(path).map_err(|e| fail(format!("cannot read {path}: {e}")))?;
    Ok(Value::Int(meta.len() as i64))
}

fn mkdir(_: &mut Ctx, args: Vec<Value>) -> Result {
    let path = text(&args[0]);
    fs::create_dir(path).map_err(|e| fail(format!("cannot make the folder {path}: {e}")))?;
    Ok(Value::Nil)
}

fn rmdir(_: &mut Ctx, args: Vec<Value>) -> Result {
    let path = text(&args[0]);
    fs::remove_dir(path).map_err(|e| fail(format!("cannot remove the folder {path}: {e}")))?;
    Ok(Value::Nil)
}

/// `scandir(path)`: the names in a folder, sorted, without `.` and `..`.
fn scandir(_: &mut Ctx, args: Vec<Value>) -> Result {
    let path = text(&args[0]);
    let entries =
        fs::read_dir(path).map_err(|e| fail(format!("cannot read the folder {path}: {e}")))?;
    let mut names: Vec<String> = entries
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    Ok(Value::List(Arc::new(
        names.into_iter().map(|n| Value::Str(n.into())).collect(),
    )))
}

fn getcwd(_: &mut Ctx, _: Vec<Value>) -> Result {
    let dir = std::env::current_dir()
        .map_err(|e| fail(format!("cannot read the current folder: {e}")))?;
    Ok(Value::Str(dir.to_string_lossy().as_ref().into()))
}

fn chdir(_: &mut Ctx, args: Vec<Value>) -> Result {
    let path = text(&args[0]);
    std::env::set_current_dir(path).map_err(|e| fail(format!("cannot change to {path}: {e}")))?;
    Ok(Value::Nil)
}

fn copy(_: &mut Ctx, args: Vec<Value>) -> Result {
    let (from, to) = (text(&args[0]), text(&args[1]));
    fs::copy(from, to).map_err(|e| fail(format!("cannot copy {from} to {to}: {e}")))?;
    Ok(Value::Nil)
}

/// `basename(path)`: the last part, as in PHP: `"/a/b.txt"` gives `"b.txt"`,
/// and a slash at the end is ignored.
fn basename_of(path: &str) -> &str {
    let trimmed = path.trim_end_matches('/');
    if trimmed.is_empty() {
        return if path.is_empty() { "" } else { "/" };
    }
    trimmed.rsplit('/').next().unwrap_or(trimmed)
}

/// `dirname(path)`: the path without its last part, as in PHP: `"a"` gives
/// `"."`, and `"/a"` gives `"/"`.
fn dirname_of(path: &str) -> &str {
    let trimmed = path.trim_end_matches('/');
    if trimmed.is_empty() {
        return if path.is_empty() { "." } else { "/" };
    }
    match trimmed.rfind('/') {
        None => ".",
        Some(i) => {
            let dir = trimmed[..i].trim_end_matches('/');
            if dir.is_empty() { "/" } else { dir }
        }
    }
}

fn basename(_: &mut Ctx, args: Vec<Value>) -> Result {
    Ok(Value::Str(basename_of(text(&args[0])).into()))
}

fn dirname(_: &mut Ctx, args: Vec<Value>) -> Result {
    Ok(Value::Str(dirname_of(text(&args[0])).into()))
}

fn stdin(_: &mut Ctx) -> Value {
    OpenFile::handle(Target::Stdin)
}

fn stdout(_: &mut Ctx) -> Value {
    OpenFile::handle(Target::Stdout)
}

fn stderr(_: &mut Ctx) -> Value {
    OpenFile::handle(Target::Stderr)
}

pub fn add(lib: &mut Library) {
    lib.handle("File")
        .constant("File stdin", stdin)
        .constant("File stdout", stdout)
        .constant("File stderr", stderr)
        .func("fopen(path string, mode string) File", fopen)
        .func("fclose(f File)", fclose)
        .func("fflush(f File)", fflush)
        .func("feof(f File) bool", feof)
        .func_checked(
            "fprintf(f File, format string, args ...any) int",
            fprintf,
            Some(fprintf_check),
        )
        .func_checked(
            "fscanf(f File, format string, vars ...&any) int",
            fscanf,
            Some(fscanf_check),
        )
        .func("fputs(s string, f File) int", fputs)
        .func("fputc(c char, f File) int", fputc)
        .func("fgetc(f File) int", fgetc)
        .func("fgets(f File) string?", fgets)
        .func("remove(path string)", remove)
        .func("rename(from string, to string)", rename)
        .func("file_get_contents(path string) string", file_get_contents)
        .func(
            "file_put_contents(path string, data string) int",
            file_put_contents,
        )
        .func("file_exists(path string) bool", file_exists)
        .func("is_file(path string) bool", is_file)
        .func("is_dir(path string) bool", is_dir)
        .func("filesize(path string) int", filesize)
        .func("mkdir(path string)", mkdir)
        .func("rmdir(path string)", rmdir)
        .func("scandir(path string) list string", scandir)
        .func("getcwd() string", getcwd)
        .func("chdir(path string)", chdir)
        .func("copy(from string, to string)", copy)
        .func("basename(path string) string", basename)
        .func("dirname(path string) string", dirname);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_split_as_in_php() {
        for (path, base, dir) in [
            ("/a/b.txt", "b.txt", "/a"),
            ("a/b/", "b", "a"),
            ("b.txt", "b.txt", "."),
            ("/b", "b", "/"),
            ("/", "/", "/"),
            ("", "", "."),
            ("a//b", "b", "a"),
        ] {
            assert_eq!(
                (basename_of(path), dirname_of(path)),
                (base, dir),
                "{path:?}"
            );
        }
    }
}
