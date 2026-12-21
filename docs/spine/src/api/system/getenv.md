# getenv

**getenv** — Read an environment variable

## Description

```c
func getenv(name string) string?
```

## Parameters

- `name`: The variable's name, such as `"HOME"`.

## Return values

The value as a `string?`, or `nil` if the variable is not set.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
string? missing = getenv("SPINE_NO_SUCH_VARIABLE");
print(missing);
string? home = getenv("HOME");
if (home != nil) {
    print("home is set");
}
```

The above example will output:

```text
nil
home is set
```

---

Part of [System and time](../system.md).
