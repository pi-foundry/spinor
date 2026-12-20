# Getting started

Install the `spine` command with Cargo (Rust 1.88 or newer, x86-64 Linux
or macOS):

```sh
cargo install spine-lang-cli
```

Until the first release reaches crates.io, build it from the repository:

```sh
git clone -b wip https://github.com/pi-foundry/spinor
cd spinor
cargo run --bin spine -- examples/pingpong.spn
```

## Run a program

A program is one `.spn` file with a `main` function:

```c
func main() {
    print("hello from Spine");
    return;
}
```

```sh
spine hello.spn                  # one worker thread per CPU
spine --workers 1 hello.spn      # one thread: a fixed, repeatable order
spine hello.spn Ana 42           # words after the file go to argc() and argv()
```

Exit codes: `0` success, `1` syntax or type error, `2` runtime error,
`3` deadlock, `64` bad command line, or the code the program passed to
`exit`. Compile errors print as
`FILE.spn:LINE:COL: message`, and runtime errors as
`FILE.spn: runtime error at LINE:COL: message`.

## Use it from Rust

The language is the `spine-lang` crate (`use spine::...`), and its
standard library is `spine-lang-stdlib`:

```rust
let lib = spine_stdlib::library();
let program = spine::compile_with(src, &lib)?;
spine::interp::run_with(&program, &lib, out, &spine::Options::default())?;
```
