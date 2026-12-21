# run

**run** — Run a program and collect its output

## Description

```c
func run(program string, args list string, input string, timeout_ms int) ProcessResult
```

Starts `program` with the arguments in `args` and waits for it to end. No
shell is involved, so spaces, `$`, `;` or `*` in an argument reach the
program exactly as written: this is the safe way to pass outside data to a
program. `program` is looked up in the folders of `PATH`.

## Parameters

- `program`: The program's name or path, such as `"git"` or `"/bin/ls"`.
- `args`: The arguments, one string each.
- `input`: Text for the program's standard input; `""` for none.
- `timeout_ms`: Stop the program after this many milliseconds; 0 for no limit.

## Return values

A `ProcessResult`. A program stopped for its timeout gives `code` -1 and `timed_out` true.

## Errors

Throws an `Error` with area `"process"` if the program cannot be started (for example, it does not exist).

## Examples

**Example #1: Arguments stay literal**

```c
ProcessResult r = run("echo", ["hello", "$HOME; rm -rf /"], "", 0);
print(r.code, trim(r.out));
```

The above example will output:

```text
0 hello $HOME; rm -rf /
```

**Example #2: Standard input, exit codes and timeouts**

```c
ProcessResult r = run("sort", [], "pear\napple\nfig\n", 5000);
print(explode("\n", trim(r.out)));
r = run("sh", ["-c", "echo oops >&2; exit 3"], "", 5000);
print(r.code, trim(r.err));
r = run("sleep", ["5"], "", 100);
print(r.code, r.timed_out);
try {
    run("no-such-program", [], "", 0);
} catch (Error e) {
    print(e.area);
}
```

The above example will output:

```text
["apple", "fig", "pear"]
3 oops
-1 true
process
```

---

Part of [Running programs](../process.md).
