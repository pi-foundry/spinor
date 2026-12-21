# difftime

**difftime** — Seconds between two times

## Description

```c
func difftime(end int, start int) float
```

## Parameters

- `end`: The later time, in Unix seconds.
- `start`: The earlier time, in Unix seconds.

## Return values

`end - start` as a `float`.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(difftime(100, 40));
```

The above example will output:

```text
60.0
```

---

Part of [System and time](../system.md).
