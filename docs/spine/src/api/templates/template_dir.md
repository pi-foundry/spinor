# template_dir

**template_dir** — Choose the folder templates load from

## Description

```c
func template_dir(path string)
```

`render`, `{% include %}` and `{% extends %}` load from this one folder. A name with a `..` part, or one that a symbolic link leads outside the folder, is refused.

## Parameters

- `path`: The folder.

## Return values

Nothing.

## Errors

Throws an `Error` with area `"template"` if the folder does not exist.

## See also

- [render](render.md)

---

Part of [Templates](../templates.md).
