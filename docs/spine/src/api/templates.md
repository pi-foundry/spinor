# Templates

Templates use [MiniJinja](https://docs.rs/minijinja), which follows
[Jinja2](https://jinja.palletsprojects.com/templates/): `{{ value }}`,
`{% if %}`, `{% for x in xs %}`, `{% include %}`, `{% extends %}` with
`{% block %}`, `{% macro %}`, and filters such as `|upper`, `|length`,
`|default(x)`, `|join(", ")`, `|urlencode`, `|tojson` and `|safe`.

HTML escaping is on for files ending in `.html`, `.htm`, `.xml` or `.svg`,
and for `render_string`. Templates cannot call Spine functions or read
files of their own: they see only the data they are given. Errors throw an
`Error` with area `"template"` that names the template and the line.

## Functions

| Function | Description |
| --- | --- |
| [template_dir](templates/template_dir.md) | Choose the folder templates load from |
| [render](templates/render.md) | Render a template file |
| [render_string](templates/render_string.md) | Render a template given as text |
