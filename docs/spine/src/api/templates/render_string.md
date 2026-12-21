# render_string

**render_string** — Render a template given as text

## Description

```c
func render_string(source string, data T) string
```

Escapes HTML, as for a `.html` file.

## Parameters

- `source`: The template text.
- `data`: Any value with a JSON form.

## Return values

The rendered text.

## Errors

As for `render`.

## Examples

**Example #1**

```c
string t = "Hi {{ name|upper }}! {% for x in items %}[{{ x }}]{% endfor %} {{ note }}";
print(render_string(t, {"name": "ana", "items": "ab", "note": "<b>"}));
```

The above example will output:

```text
Hi ANA! [a][b] &lt;b&gt;
```

---

Part of [Templates](../templates.md).
