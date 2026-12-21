# json_encode

**json_encode** — A value as compact JSON

## Description

```c
func json_encode(x T) string
```

## Parameters

- `x`: Any value with a JSON form.

## Return values

The JSON text, with no spaces.

## Errors

Throws an `Error` with area `"json"` for a value with no JSON form (a channel, a handle, NaN).

## Examples

**Example #1**

```c
struct Point {
    int x;
    int y;
}

func main() {
    print(json_encode(Point{x: 1, y: 2}));
    print(json_encode({"tags": ["a", "b"], "empty": []}));
    print(json_encode([1.5, 2.0]));
    return;
}
```

The above example will output:

```text
{"x":1,"y":2}
{"empty":[],"tags":["a","b"]}
[1.5,2.0]
```

---

Part of [JSON](../json.md).
