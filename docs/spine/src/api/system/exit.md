# exit

**exit** — End the program with an exit code

## Description

```c
func exit(code int)
```

Ends the whole program at once, every spin included, as C's `exit` does.
No `catch` stops it. Standard output is flushed first.

## Parameters

- `code`: The exit code: 0 for success.

## Return values

It does not return.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print("done");
exit(0);
print("never printed");
```

The above example will output:

```text
done
```

---

Part of [System and time](../system.md).
