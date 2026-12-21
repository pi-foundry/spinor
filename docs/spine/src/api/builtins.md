# Built-ins

These are part of the language rather than the library: the checker knows
each of them, and some take any type. `Error` is the struct that every
failing function throws.

## Types

### Error

```c
struct Error {
    string area;
    string msg;
}
```

What a failing library function throws, and what `throw` makes with
`throw Error{area: "parse", msg: "bad number"};`. `area` names the part of
the library (`"math"`, `"file"`, `"http"` ...), and `msg` says what went
wrong.

## Functions

| Function | Description |
| --- | --- |
| [print](builtins/print.md) | Print values on one line |
| [sleep](builtins/sleep.md) | Pause the current spin |
| [chan](builtins/chan.md) | Make a channel |
| [close](builtins/close.md) | Close a channel |
| [len](builtins/len.md) | The length of a string, collection or channel |
| [recv](builtins/recv.md) | Receive, and tell whether the channel is still open |
| [append](builtins/append.md) | A list or set with one more element |
| [has](builtins/has.md) | Whether a collection holds a value |
| [delete](builtins/delete.md) | Remove a dict key, a set element or a list element |
