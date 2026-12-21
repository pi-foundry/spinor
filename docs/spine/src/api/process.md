# Running programs

Two functions start other programs, using tokio's process support. While a
program runs, the spin that started it waits without holding its worker
thread, so other spins keep running.

## Types

### ProcessResult

```c
struct ProcessResult {
    int code;
    string out;
    string err;
    bool timed_out;
}
```

What `run` returns: the exit code, everything the program wrote to its
standard output and standard error, and whether it was stopped for taking
too long.

## Functions

| Function | Description |
| --- | --- |
| [run](process/run.md) | Run a program and collect its output |
| [system](process/system.md) | Run a shell command |
