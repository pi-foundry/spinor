# log_file

**log_file** — Log to a file, with rotation

## Description

```c
func log_file(path string, max_bytes int, keep int)
```

Writes later lines to `path`, appending. Once the file passes
`max_bytes`, it becomes `path.1` (the old `.1` becomes `.2`, and so on)
and a new file starts; `keep` old files stay. Rotation is the
[file-rotate](https://crates.io/crates/file-rotate) crate's.

## Parameters

- `path`: The log file; `""` goes back to standard error.
- `max_bytes`: The size that starts a new file; 0 never rotates.
- `keep`: How many old files to keep (at least 1).

## Return values

Nothing.

## Errors

Throws an `Error` with area `"log"` if the file cannot be opened.

## Examples

**Example #1**

```c
log_file("server.log", 1048576, 5);
log_info("started", {"port": "8080"});
log_file("", 0, 0);
print(file_exists("server.log"));
remove("server.log");
```

The above example will output:

```text
true
```

---

Part of [Logging](../logging.md).
