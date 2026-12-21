# render

**render** — Render a template file

## Description

```c
func render(name string, data T) string
```

## Parameters

- `name`: The template's file name inside the template folder, such as `"page.html"`.
- `data`: Any value with a JSON form; a struct or dict gives the template its names.

## Return values

The rendered text.

## Errors

Throws an `Error` with area `"template"` for a missing template, a refused name, a syntax error or an undefined value.

## Examples

**Example #1: A page that extends a layout**

```c
mkdir("templates");
file_put_contents("templates/base.html", "<title>{% block title %}{% endblock %}</title>");
file_put_contents("templates/page.html",
    "{% extends \"base.html\" %}{% block title %}{{ title }}{% endblock %}");
template_dir("templates");
print(render("page.html", {"title": "Tom & Jerry"}));
try {
    render("../secret.txt", {"a": 1});
} catch (Error e) {
    print(e.area);
}
remove("templates/base.html");
remove("templates/page.html");
rmdir("templates");
```

The above example will output:

```text
<title>Tom &amp; Jerry</title>
template
```

---

Part of [Templates](../templates.md).
