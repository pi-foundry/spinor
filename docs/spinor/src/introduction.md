<div class="logo">
  <img class="on-light" src="images/spinor-light.png" alt="spinor" width="240">
  <img class="on-dark" src="images/spinor-dark.png" alt="spinor" width="240">
</div>

# spinor

**Go-style goroutines for Rust.** spinor runs many small tasks, called
**spins**, on a pool of worker threads. Each spin has its own stack. Spins
talk to each other over channels, the way goroutines do in Go.

spinor was built by reading Go's own runtime, in
[`src/runtime`](https://github.com/golang/go/tree/master/src/runtime),
and copying its ideas into Rust: the G, M and P model, local run queues,
work stealing, parking, and channels.

spinor is **syntax-agnostic**. It knows nothing about any language. Its
API is plain Rust closures, channels of any value type, and a few
scheduling calls. [Spine](https://pi-foundry.github.io/spine/), a small
C-like language, is its first host; yours can be another.

This book covers:

- [Getting started](getting-started.md): add spinor and run a first spin.
- [The API](api.md): every function and type, on one page.
- [Hosting a language](embedding.md): how to map `go`, channels and
  errors of your own language onto spinor.
- [How it works](how-it-works.md): stacks, switching, workers, parking.
- [Performance and limits](limits.md): measured results and what is
  missing.
