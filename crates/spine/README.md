<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" type="image/webp" srcset="https://raw.githubusercontent.com/pi-foundry/spinor/wip/assets/logos/spine-dark.webp">
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/pi-foundry/spinor/wip/assets/logos/spine-dark.png">
    <source type="image/webp" srcset="https://raw.githubusercontent.com/pi-foundry/spinor/wip/assets/logos/spine-light.webp">
    <img alt="Spine" src="https://raw.githubusercontent.com/pi-foundry/spinor/wip/assets/logos/spine-light.png" width="480">
  </picture>
</p>

# Spine

**A small C-like language with goroutines.** Spine looks like classic C
(semicolons, braces, typed declarations, `if`, `while` and `for`, no
pointers),
writes functions the Go way, and starts concurrent tasks with `spin`.
Spins talk over channels. It runs on the
[spinor](https://crates.io/crates/spinor) runtime, one worker thread per
CPU.

```c
struct Point {
    int x;
    int y;
}

func walk(start Point, steps int, out chan Point) {
    Point p = start;
    int i = 0;
    while (i < steps) {
        p.x = p.x + 1;
        out <- p;                  // sends a copy
        i = i + 1;
    }
    close(out);
    return;
}

func main() {
    chan Point out = chan(0);
    spin walk(Point{x: 0, y: 7}, 3, out);
    Point p;
    while (recv(out, p)) {         // false once the channel is closed
        print(p);
    }
    return;
}
```

## Install and run

```sh
cargo install spine-lang-cli      # installs the `spine` command
spine program.spn
spine --workers 1 program.spn      # one thread, fixed order
spine program.spn a b              # a and b go to argc() and argv()
```

Exit codes: `0` success, `1` compile error, `2` runtime error, `3`
deadlock, `64` bad usage, or the code the program passed to `exit`.

## The language in short

- **Types:** `int`, `float`, `char`, `bool`, `string`, `chan T`, structs,
  tuples, lists, dicts and sets. Numbers convert as in C, and casts like `(int) x` do the
  rest. A function can return a tuple: `int q, int r = divmod(a, b);`.
- **Collections:** `list int`, `dict string int` and `set string`, with
  literals `[1, 2]`, `{"a": 1}` and `{"a", "b"}`, indexing `xs[i]` and
  `d[k]`, and `for (int x in xs)` loops, which also read a channel until it
  is closed. Dict keys and set elements come
  out in sorted order.
- **nil and exceptions:** only an optional type such as `int?` or `Node?`
  can hold `nil`. `throw` takes any value and `catch` picks it by its
  type, in the style of early C++. Runtime errors arrive as the built-in
  `struct Error { string area; string msg; }`.
- **Values everywhere:** assigning, passing, `spin` arguments and channel
  sends all make copies. Only channels are shared.
- **Names:** keywords are lowercase. Only struct names start with a
  capital letter.
- **Functions:** `func add(a int, b int) int { return a + b; }`. Every
  path must end in `return`.
- **Concurrency:** `spin f(args);`, `yield;`, `c <- v;`, `<-c`,
  `recv(c, v)`, `for (T v in c)`, `close(c)`, `sleep(ms)`.
- **One file, one program.** No modules.
- A type checker finds mistakes before the program runs. If every spin is
  blocked, the program stops with a deadlock error, like Go.

Examples and a full guide to writing Spine are in the
[repository](https://github.com/pi-foundry/spinor).

## License

MIT License - Copyright (c) 2026 Antonio Ognio

Made with ❤ from 🇵🇪. El Perú es clave 🔑.
