# JSON

From [serde_json](https://crates.io/crates/serde_json). Spine values map
to JSON this way:

| Spine | JSON |
| --- | --- |
| `int`, `float` | number |
| `string`, `char` | string |
| `bool` | `true`, `false` |
| `nil` | `null` (only an optional type, `T?`, takes `null`) |
| `list T`, `set T`, tuples | array |
| `dict string T`, `dict int T` | object (keys become strings, and back) |
| structs | object, fields in declared order |
| channels, handles | no JSON form |

Errors throw an `Error` with area `"json"` that says where:
`$.items[2].price: expected a float, found a string`.

## Functions

| Function | Description |
| --- | --- |
| [json_encode](json/json_encode.md) | A value as compact JSON |
| [json_pretty](json/json_pretty.md) | A value as indented JSON |
| [json_decode](json/json_decode.md) | Read JSON into a typed value |
| [json_valid](json/json_valid.md) | Whether a string is JSON |
