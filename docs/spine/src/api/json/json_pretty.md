# json_pretty

**json_pretty** — A value as indented JSON

## Description

```c
func json_pretty(x T) string
```

## Parameters

- `x`: Any value with a JSON form.

## Return values

The JSON text, indented by two spaces.

## Errors

As for `json_encode`.

## Examples

**Example #1**

```c
print(json_pretty({"name": "a", "qty": "1"}));
```

The above example will output:

```text
{
  "name": "a",
  "qty": "1"
}
```

---

Part of [JSON](../json.md).
