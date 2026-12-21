# putchar

**putchar** — Write one character

## Description

```c
func putchar(c char) int
```

Writes the character `c` to standard output.

## Parameters

- `c`: The character to write.

## Return values

The character's code as an `int`.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
putchar('o');
putchar('k');
putchar('\n');
```

The above example will output:

```text
ok
```

---

Part of [Input and output](../stdio.md).
