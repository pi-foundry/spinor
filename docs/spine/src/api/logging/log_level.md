# log_level

**log_level** — Choose which lines are written

## Description

```c
func log_level(level string)
```

## Parameters

- `level`: `"debug"`, `"info"` (the default), `"warn"` or `"error"`: lines below it are dropped.

## Return values

Nothing.

## Errors

Throws an `Error` with area `"log"` for an unknown level.

## Examples

**Example #1**

```c
log_level("warn");
log_info("dropped", {});
try {
    log_level("loud");
} catch (Error e) {
    print(e.msg);
}
```

The above example will output:

```text
unknown level "loud"; use debug, info, warn or error
```

---

Part of [Logging](../logging.md).
