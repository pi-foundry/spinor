//! `spine [--workers N] FILE.spn [ARGS...]`: run a Spine program with the
//! standard library. See the library part of this crate for the details.

fn main() -> std::process::ExitCode {
    spine_cli::run_cli(spine_stdlib::library())
}
