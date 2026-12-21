# srand

**srand** — Seed the random numbers

## Description

```c
func srand(seed int)
```

Starts the numbers of `rand` again from `seed`. Use `srand(time())` for a different sequence on each run.

## Parameters

- `seed`: Any int.

## Return values

Nothing.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
srand(42);
int a = rand();
srand(42);
print(a == rand());
```

The above example will output:

```text
true
```

---

Part of [System and time](../system.md).
