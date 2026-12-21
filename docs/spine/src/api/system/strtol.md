# strtol

**strtol** — Read a whole string as an integer in a base

## Description

```c
func strtol(s string, base int) int
```

Reads `s` as a number written in `base`. Unlike C, the whole string must
be the number, so a typing mistake is not silently cut short. Base 0
follows C's prefixes: `0x` for 16, `0` for 8, otherwise 10.

## Parameters

- `s`: The text: digits, with an optional sign.
- `base`: 2 to 36, or 0 to read the base from the prefix.

## Return values

The number.

## Errors

Throws an `Error` with area `"strtol"` when `s` is not a number in that base.

## Examples

**Example #1**

```c
print(strtol("ff", 16), strtol("0x1F", 0), strtol("101", 2));
try {
    strtol("12x", 10);
} catch (Error e) {
    print(e.msg);
}
```

The above example will output:

```text
255 31 5
"12x" is not a number in base 10
```

---

Part of [System and time](../system.md).
