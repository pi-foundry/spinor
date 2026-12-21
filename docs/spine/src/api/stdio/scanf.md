# scanf

**scanf** — Read formatted input into variables

## Description

```c
func scanf(format string, vars ...&any) int
```

Reads standard input as C's `scanf` does, storing each converted value in
the next variable. The variables may be written with `&` in front, as in
C, so C lines paste unchanged: `scanf("%d", &n)` and `scanf("%d", n)` do
the same. This is the only place Spine allows `&`.

The integer conversions and `%n` store into an `int`, the float
conversions into a `float`, `%c` into a `char` (or a `string` with a width,
like `%3c`), and `%s` and `%[...]` into a `string`.

## Parameters

- `format`: What to read, with one conversion for each variable.
- `vars`: The variables to fill.

## Return values

How many variables were stored, or `EOF` (-1) if the input ended before the first one.

## Errors

A conversion that does not suit its variable is a compile error, or an `Error` with area `"format"` for a format made at run time.

## Examples

**Example #1: Reading numbers until the input ends**

```c
int n = 0;
int total = 0;
while (scanf("%d", &n) == 1) {
    total = total + n;
}
print("total:", total);
```

With this input:

```text
3 4
5
```

The above example will output:

```text
total: 12
```

---

Part of [Input and output](../stdio.md).
