# json_decode

**json_decode** — Read JSON into a typed value

## Description

```c
func json_decode(s string) T
```

Reads JSON into the type the program asks for, which comes from where the
result goes: `Person p = json_decode(s);`. Missing struct fields get their
zero value, and extra JSON fields are ignored, so a program can read only
the parts of a large document it needs.

## Parameters

- `s`: The JSON text.

## Return values

A value of the type the context asks for.

## Errors

Throws an `Error` with area `"json"` if `s` is not JSON or does not fit the type, naming the place: `$.name: expected a string, found a whole number`.

## Examples

**Example #1**

```c
struct Person {
    string name;
    int age;
    list string tags;
}

func main() {
    Person p = json_decode("{\"name\": \"Ana\", \"age\": 30, \"city\": \"Lima\"}");
    print(p.name, p.age, p.tags);
    list int xs = json_decode("[1, 2, 3]");
    print(sum(xs));
    try {
        Person bad = json_decode("{\"name\": 5}");
    } catch (Error e) {
        print(e.msg);
    }
    return;
}
```

The above example will output:

```text
Ana 30 []
6
$.name: expected a string, found a whole number
```

---

Part of [JSON](../json.md).
