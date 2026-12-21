# sscanf

**sscanf** — Read formatted values from a string

## Description

```c
func sscanf(s string, format string, vars ...&any) int
```

Works like `scanf`, reading the string `s` instead of standard input.

## Parameters

- `s`: The text to read.
- `format`: What to read, with one conversion for each variable.
- `vars`: The variables to fill.

## Return values

How many variables were stored, or `EOF` (-1) if `s` ended before the first one.

## Errors

As for `scanf`.

## Examples

**Example #1**

```c
int count = 0;
string fruit = "";
float price = 0.0;
int got = sscanf("12 apples 2.5", "%d %s %f", &count, &fruit, &price);
print(got, count, fruit, price);
```

The above example will output:

```text
3 12 apples 2.5
```

---

Part of [Input and output](../stdio.md).
