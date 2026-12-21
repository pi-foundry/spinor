# clock

**clock** — Processor time used

## Description

```c
func clock() int
```

The processor time the program has used so far, for timing code. Divide by `CLOCKS_PER_SEC` for seconds.

## Parameters

This function has no parameters.

## Return values

Processor time in millionths of a second.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
int start = clock();
int total = 0;
for (int i = 0; i < 100000; i = i + 1) {
    total = total + i;
}
float seconds = (float) (clock() - start) / CLOCKS_PER_SEC;
print(seconds >= 0.0);
```

The above example will output:

```text
true
```

---

Part of [System and time](../system.md).
