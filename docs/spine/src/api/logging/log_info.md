# log_info

**log_info** — Log a normal event

## Description

```c
func log_info(msg string, fields dict string string)
```

Writes a line at level `info`. The `fields` are added to the line; they cannot replace `time`, `level` or `msg`.

## Parameters

- `msg`: What happened.
- `fields`: Extra details; `{}` for none.

## Return values

Nothing.

## Errors

None: this function does not throw.

## Examples

**Example #1: Logging to a file and reading it back**

```c
struct Line {
    string level;
    string msg;
    string user;
}

func main() {
    log_file("app.log", 0, 1);
    log_info("signed in", {"user": "ana"});
    log_debug("not written: below the level", {});
    log_warn("slow answer", {});
    log_file("", 0, 0);
    for (string text in explode("\n", trim(file_get_contents("app.log")))) {
        Line l = json_decode(text);
        print(l.level, l.msg, "[" + l.user + "]");
    }
    remove("app.log");
    return;
}
```

The above example will output:

```text
info signed in [ana]
warn slow answer []
```

---

Part of [Logging](../logging.md).
