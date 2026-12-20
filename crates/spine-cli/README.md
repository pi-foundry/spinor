<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" type="image/webp" srcset="https://raw.githubusercontent.com/pi-foundry/spinor/wip/assets/logos/spine-dark.webp">
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/pi-foundry/spinor/wip/assets/logos/spine-dark.png">
    <source type="image/webp" srcset="https://raw.githubusercontent.com/pi-foundry/spinor/wip/assets/logos/spine-light.webp">
    <img alt="Spine" src="https://raw.githubusercontent.com/pi-foundry/spinor/wip/assets/logos/spine-light.png" width="480">
  </picture>
</p>

# spine-lang-cli

The `spine` command runs programs written in
[Spine](https://crates.io/crates/spine-lang), a small C-like language with
spins (goroutines) and channels, built on the
[spinor](https://crates.io/crates/spinor) runtime.

```sh
cargo install spine-lang-cli
spine program.spn
spine --workers 1 program.spn      # one thread, fixed order
spine program.spn a b              # a and b go to argc() and argv()
```

Exit codes: `0` success, `1` compile error, `2` runtime error, `3`
deadlock, `64` bad usage, or the code the program passed to `exit`.

The language, examples and guides are in the
[repository](https://github.com/pi-foundry/spinor).

## License

MIT License - Copyright (c) 2026 Antonio Ognio

Made with ❤ from 🇵🇪. El Perú es clave 🔑.
