# sleep

**sleep** — Pause the current spin

## Description

```c
func sleep(ms int)
```

Pauses the spin that calls it for `ms` milliseconds. Other spins keep
running on the same worker thread meanwhile, as with Go's `time.Sleep`.

## Parameters

- `ms`: How long to wait, in milliseconds (0 or more).

## Return values

Nothing.

## Errors

A negative `ms` stops the program with a runtime error.

## Examples

**Example #1**

```c
int start = time_ms();
sleep(50);
print(time_ms() - start >= 50);
```

The above example will output:

```text
true
```

---

Part of [Built-ins](../builtins.md).
