# Logging

Structured logs, one JSON object a line:
`{"time":"2026-12-20T22:41:07.512Z","level":"info","msg":"started","port":"8080"}`.
Lines go to standard error unless `log_file` names a file. Each line is
written whole and flushed at once, so lines from different spins never
mix, and a crash loses nothing already logged.

## Functions

| Function | Description |
| --- | --- |
| [log_info](logging/log_info.md) | Log a normal event |
| [log_debug](logging/log_debug.md) | Log a detail for debugging |
| [log_warn](logging/log_warn.md) | Log something worth a look |
| [log_error](logging/log_error.md) | Log a failure |
| [log_level](logging/log_level.md) | Choose which lines are written |
| [log_file](logging/log_file.md) | Log to a file, with rotation |
