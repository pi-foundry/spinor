# rand

**rand** — A pseudo-random number

## Description

```c
func rand() int
```

The next number from the sample generator in the C standard, so a seed
gives the same numbers on every machine. A run starts as if `srand(1)` had
been called. Good for games and simulations, never for secrets.

## Parameters

This function has no parameters.

## Return values

A number from 0 to `RAND_MAX` (32767).

## Errors

None: this function does not throw.

## Examples

**Example #1: Rolling a die**

```c
srand(1);
print(rand(), rand());
int die = rand() % 6 + 1;
print(die >= 1 && die <= 6);
```

The above example will output:

```text
16838 5758
true
```

---

Part of [System and time](../system.md).
