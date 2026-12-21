# Built-ins

These are part of the language rather than the library: the checker knows
each of them, and some take any type. `Error` is the struct that every
failing function throws.

## Function values

A function type is written `func(int, string) bool`, or `func()` for one
with no parameters and no result. A `func` literal makes a function value,
and so does the name of a function:

```c
int k = 3;
func(int) int times = func (x int) int { return x * k; };
func(int) int sq = square;      // a named function as a value
print(times(5), sq(4));
```

A literal copies the outer variables it uses when it is made, and can only
read those copies, so a function value shares nothing and can go to a spin
or through a channel safely. A function value has no zero value, cannot be
compared with `==`, and has no JSON form. Library functions are not
values: wrap one in a literal. `map`, `filter`, `reduce`, `sort_by`, `any`
and `all` in [Collections](collections.md) take function values.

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
