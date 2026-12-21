# time_ms

**time_ms** — Now, in milliseconds since 1970

## Description

```c
func time_ms() int
```

## Parameters

This function has no parameters.

## Return values

Milliseconds since 1970-01-01 UTC. `time_ms() / 1000` is `time()`.

## Errors

None: this function does not throw.

## Examples

**Example #1: Timing a piece of code**

```c
int start = time_ms();
sleep(20);
int took = time_ms() - start;
print(took >= 20);
```

The above example will output:

```text
true
```

---

Part of [Time zones and RFC 3339](../time.md).
