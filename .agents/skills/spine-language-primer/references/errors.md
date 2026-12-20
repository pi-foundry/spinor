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
| ``expected a char, found an int (convert it with a cast: `(char) ...`)`` | Narrowing needs a cast: `char c = (char) n;`. The same for a float into an int. |
| `` `%` needs ints, found a float `` | `%` and the bitwise operators work on ints only. Use `(int)`, or the stdlib's `fmod` once it exists. |
| ``cannot cast an int to a bool`` | Compare instead: `n != 0`. |
| `expected a string, found an int` (on `+`) | There is no number-to-string conversion. Use `print("n =", n)`. |
| ``undeclared variable `x` `` | Declare it with a type first: `int x = 3;`. |
| ``` `x` is already declared in this block ``` | Use assignment `x = ...;`, or another name. |
| ``` `f` takes 1 argument(s), got 2 ``` | Match the parameter list. |
| ``unknown function `foo` `` | Define it; the built-ins are `print`, `sleep`, `chan`, `close`, `len`, `recv`, `append`, `has` and `delete`. |
| ``expected a name for the variable, found `list` `` | `list`, `dict`, `set` and `in` are keywords now. Rename the variable. |
| ``` `print` is a built-in function ``` | Choose another name for your function. |
| ``` `len` needs a string or a channel ``` | `len` works on strings and channels only. |
| ``` `recv` needs a channel ``` / `the second argument of recv must be a variable or field` | Write `recv(c, v)` with a channel and a declared variable or field of the element type. |
| ``expected an int, found nil (only an optional type such as `int?` can hold nil)`` | Declare the variable as `int?`. |
| ``this int? may be nil: check it with `!= nil` first, or cast it with `(int) ...` `` | Wrap the use in `if (x != nil) { ... }`, or cast it. The same message appears for `p.x` on a `P?`. |
| ``` `throw;` (throw again) is only allowed inside a catch ``` | Give a value: `throw Error{area: "app", msg: "..."};`. |
| ``` `catch (...)` must be the last catch ``` | Move it below the typed catches. |
| `an int is already caught above` | Remove the second catch for the same type. |
| ``` `Error` is a built-in struct: `struct Error { string area; string msg; }` ``` | Use the built-in `Error`, or name your struct differently. |
| ``cannot tell what this list holds; declare it first, as in `list int xs = [];` `` | `[]` and `{}` need a declared type. The same for an empty dict or set. |
| ``` `dict float int`: a float cannot be a key; ... ``` | Keys and set elements are ints, chars, bools, strings, or tuples and structs of those. |
| ``cannot index an int; `[...]` works on lists, dicts and strings`` | Only those can be indexed. A set has no index: use `has` or a loop. |
| `a string cannot be changed in place; build a new one` | `s[i] = c` is not allowed. Build a new string. |
| ``the loop variable `x` must be an int, the type the collection holds, not a string`` | Match the element type: `for (int x in xs)`. A dict gives its keys, a string its chars. |
| ``the first argument of `delete` must be a variable, a field or an element`` | `delete` changes the collection in place, so give it something it can change. |
| ``struct `S` contains itself`` | Structs are values. Use an optional field (`S? next;`), hold an id, or send messages instead. |
| ``field `x` (chan int) needs a value`` | Set every `chan` field in a struct literal. |

## Runtime errors (exit code 2)

Printed as `FILE.spn: runtime error at LINE:COL: message`.

| Message | Cause |
| --- | --- |
| `uncaught exception: VALUE` | A `throw` that no `catch` took. Runtime errors below can be caught as an `Error` with area `"runtime"`. |
| `nil cannot be cast to int` | A cast of a `T?` that held `nil`. It throws an `Error` with area `"nil"`. |
| `index 5 is out of range for length 3` | A list or string index below 0 or past the end. |
| `key "x" not found` | Assigning into a field of a missing dict entry (`d[k].x = 1`). Plain `d[k] = v` adds the key. |
| `division by zero` | `/` or `%` by `0`. |
| `integer overflow` | An `int` result outside 64 bits. |
| `shift by N is out of range (0 to 63)` | A `<<` or `>>` by a negative amount or by 64 or more. |
| `1e30 does not fit in an int` / `-1 is not a character` | A cast whose value has no place in the target type. |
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
