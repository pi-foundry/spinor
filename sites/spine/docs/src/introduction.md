<div class="logo">
  <img class="on-light" src="images/spine-light.png" alt="Spine" width="240">
  <img class="on-dark" src="images/spine-dark.png" alt="Spine" width="240">
</div>

# Spine

**A small C-like language with goroutines.** Spine looks like classic C:
semicolons, braces, typed declarations and no pointers. Functions are
written the Go way, with the result type after the parameters, and every
function ends in `return`. `spin f(args);` starts a function as a
concurrent task, a **spin**, and spins talk over channels.

Spine runs on [spinor](https://pi-foundry.github.io/spinor/), a Go-style
runtime for Rust, with one worker thread per CPU. It is a toy language on
purpose: small enough to learn in an afternoon, large enough for real toy
programs.

```c
{{#include ../../../../examples/structs.spn}}
```

This book covers:

- [Getting started](getting-started.md): install the `spine` command and
  run a program.
- [The language](language.md): every type, statement and built-in.
- [The standard library](stdlib.md): functions always in scope.
- [Patterns](references/patterns.md) for spins and channels, and the
  [error messages](references/errors.md) with their fixes.
