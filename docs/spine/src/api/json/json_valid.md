# json_valid

**json_valid** — Whether a string is JSON

## Description

```c
func json_valid(s string) bool
```

## Parameters

- `s`: The text.

## Return values

`true` if `s` is a JSON document.

## Errors

None: this function does not throw.

## Examples

**Example #1**

```c
print(json_valid("{\"a\": 1}"), json_valid("{a: 1}"));
```

The above example will output:

```text
true false
```

---

Part of [JSON](../json.md).
