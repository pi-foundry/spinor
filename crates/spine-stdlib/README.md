<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" type="image/webp" srcset="https://raw.githubusercontent.com/pi-foundry/spinor/wip/assets/logos/spine-dark.webp">
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/pi-foundry/spinor/wip/assets/logos/spine-dark.png">
    <source type="image/webp" srcset="https://raw.githubusercontent.com/pi-foundry/spinor/wip/assets/logos/spine-light.webp">
    <img alt="Spine" src="https://raw.githubusercontent.com/pi-foundry/spinor/wip/assets/logos/spine-light.png" width="480">
  </picture>
</p>

# spine-lang-stdlib

The standard library of [Spine](https://crates.io/crates/spine-lang), a
small C-like language with spins (goroutines) and channels. It follows
the C standard library first, with a few picks from PHP and Python where
C has nothing, and keeps each area to about 20 functions. Every function
is always in scope: Spine has no module system.

```rust
let lib = spine_stdlib::library();
let program = spine::compile_with(src, &lib)?;
spine::interp::run_with(&program, &lib, out, &options)?;
```

The `spine` command
([spine-lang-cli](https://crates.io/crates/spine-lang-cli)) always loads
it. A failing function throws Spine's built-in
`struct Error { string area; string msg; }`.

Areas so far: input and output (`<stdio.h>` without files: C-compatible
`printf` and `scanf`, `sprintf`, `sscanf`, `getchar`, `putchar`, `puts`),
strings and characters (`<string.h>`, `<ctype.h>` and seven PHP helpers),
math (`<math.h>`), system and time (`<stdlib.h>` and `<time.h>`),
Python-style collection helpers, Go-style `WaitGroup` and `Mutex`, and
files and folders (C's `FILE` functions and PHP's file functions),
C's constants (`EOF`, `RAND_MAX`, `M_PI`, `stdin`, `stdout`, `stderr`),
and web applications: TCP sockets, an HTTP server with routes, static
files, limits, graceful shutdown and optional TLS, an HTTP client,
WebSockets, JSON mapped to Spine's types, Jinja-style templates,
structured logging to rotating files, time zones and RFC 3339, URL
parsing, base64, MD5 and SHA-256, statistics, and running other programs.

These use established crates rather than code of our own: axum and
hyper, reqwest, rustls, tokio-tungstenite, serde_json, MiniJinja, jiff,
url, base64, md-5, sha2, statrs, num-integer and file-rotate. Network I/O
and child processes run on a small tokio runtime.
A spin that waits on the network parks without holding a worker thread;
`spine_stdlib::bridge` is the code that connects the two, and custom
hosts may use it for crates of their own.

## License

MIT License - Copyright (c) 2026 Antonio Ognio

Made with ❤ from 🇵🇪. El Perú es clave 🔑.
