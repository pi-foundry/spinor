# Spine error messages and fixes

Messages are copied from the current compiler and runtime.

## Compile errors (exit code 1)

Printed as `FILE.spn:LINE:COL: message`. The checker reports every type
error it finds, not only the first one.

| Message | Fix |
| --- | --- |
| ``function `f` must end with `return;` on every path`` | Add `return;` at the end, or on every branch. `main` needs it too. |
| ``function `f` must end with `return` (an int) on every path`` | An `if` without `else` does not count. Add a final `return value;`. |
| ``struct names start with a capital letter: `point` `` | Rename the struct `Point`. |
| ``` `Main` starts with a capital letter; only struct names do ``` | Functions, variables, parameters and fields start lowercase. |
| ``` `main` takes no parameters and returns nothing ``` | Write `func main() { ...; return; }`. |
| ``no `main` function`` | Add `func main()`. |
| ``` `c` needs a value: a chan int has no zero value ``` | Initialize it: `chan int c = chan(0);`. The same applies to a struct that has a `chan` field: build it with a literal. |
| `cannot tell what this channel carries; declare it first` | `chan(n)` needs a `chan T` type from context. Declare a variable or pass it to a `chan T` parameter. |
| `expected a bool, found an int` | Conditions must be `bool`: write `if (n != 0)`, not `if (n)`. |
| `expected a string, found an int` (on `+`) | There is no number-to-string conversion. Use `print("n =", n)`. |
| ``undeclared variable `x` `` | Declare it with a type first: `int x = 3;`. |
| ``` `x` is already declared in this block ``` | Use assignment `x = ...;`, or another name. |
| ``` `f` takes 1 argument(s), got 2 ``` | Match the parameter list. |
| ``unknown function `foo` `` | Define it; there are only six built-ins. |
| ``` `print` is a built-in function ``` | Choose another name for your function. |
| ``` `len` needs a string or a channel ``` | `len` works on strings and channels only. |
| ``` `recv` needs a channel ``` / `the second argument of recv must be a variable or field` | Write `recv(c, v)` with a channel and a declared variable or field of the element type. |
| ``struct `S` contains itself`` | Structs are values. Hold an id or send messages instead. |
| ``field `x` (chan int) needs a value`` | Set every `chan` field in a struct literal. |

## Runtime errors (exit code 2)

Printed as `FILE.spn: runtime error at LINE:COL: message`.

| Message | Cause |
| --- | --- |
| `division by zero` | `/` or `%` by `0`. |
| `integer overflow` | An `int` result outside 64 bits. |
| `send on closed channel` | A `c <- v` after `close(c)`. Only the sender should close, and only once it is done. |
| `close of closed channel` | `close(c)` twice. |
| ``stack overflow in a call to `f` `` | Recursion too deep for the 8 MiB spin stack. Use a loop. |
| `sleep needs milliseconds >= 0` / `chan needs a size >= 0` | Negative argument. |

## Deadlock (exit code 3)

`FILE.spn: all spins are asleep - deadlock! (N blocked)`

Every live spin is waiting and nothing can wake one. Check that each
receive has a sender, each unbuffered send has a receiver, and each
`while (recv(c, v))` loop's channel is closed by its sender.

## A program that never ends

A spin that loops forever (for example `while (true) { yield; }`) keeps
the program alive, because the program ends only when every spin has
finished. Give every loop a way out.
