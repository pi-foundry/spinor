# getchar

**getchar** — Read one character

## Description

```c
func getchar() int
```

Reads the next character of standard input, as C's `getchar` does.

## Parameters

This function has no parameters.

## Return values

The character's code as an `int`, or `EOF` (-1) at the end of the input. Write `(char) c` to use it as a `char`.

## Errors

None: this function does not throw.

## Examples

**Example #1: Counting lines**

```c
int lines = 0;
int c = getchar();
while (c != EOF) {
    if (c == '\n') {
        lines = lines + 1;
    }
    c = getchar();
}
print(lines, "lines");
```

With this input:

```text
one
two
three
```

The above example will output:

```text
3 lines
```

---

Part of [Input and output](../stdio.md).
