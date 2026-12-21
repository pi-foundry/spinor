# system

**system** — Run a shell command

## Description

```c
func system(command string) int
```

Runs `command` through `/bin/sh -c`, as C's `system()` does. The command
shares the program's standard input and output. Shell syntax such as
pipes works here, which is also the danger: never build `command` from
text a user typed. Use `run` for that.

## Parameters

- `command`: A shell command line.

## Return values

The command's exit code.

## Errors

Throws an `Error` with area `"process"` if the shell cannot be started.

## Examples

**Example #1**

```c
int status = system("exit 7");
print(status);
```

The above example will output:

```text
7
```

---

Part of [Running programs](../process.md).
