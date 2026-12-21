# log_debug

**log_debug** — Log a detail for debugging

## Description

```c
func log_debug(msg string, fields dict string string)
```

Writes a line at level `debug`, but only after `log_level("debug")`.

## Parameters

- `msg`: What happened.
- `fields`: Extra details; `{}` for none.

## Return values

Nothing.

## Errors

None: this function does not throw.

## See also

- [log_level](log_level.md)
- [log_info](log_info.md)

---

Part of [Logging](../logging.md).
