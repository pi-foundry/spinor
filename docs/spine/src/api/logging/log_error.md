# log_error

**log_error** — Log a failure

## Description

```c
func log_error(msg string, fields dict string string)
```

## Parameters

- `msg`: What happened.
- `fields`: Extra details; `{}` for none.

## Return values

Nothing.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
try {
    file_get_contents("settings.json");
} catch (Error e) {
    log_error("cannot read the settings", {"area": e.area, "error": e.msg});
}
```

---

Part of [Logging](../logging.md).
