//! Templates with MiniJinja: Jinja2 syntax (`{{ x }}`, `{% if %}`,
//! `{% for %}`, filters, `{% include %}`, `{% extends %}` and blocks).
//!
//! - `template_dir(path)` names the one folder templates load from.
//!   Names are relative to it; a name with a `..` part, a part starting
//!   with a dot, or a path that leads outside the folder (through a
//!   symbolic link, say) is refused.
//! - `render(name, data)` renders a template from that folder;
//!   `render_string(source, data)` renders a template given as text.
//!   `data` is any Spine value; a struct or dict gives the template its
//!   top-level names.
//! - HTML escaping is on for files ending in `.html`, `.htm`, `.xml` or
//!   `.svg`, and for `render_string`. `{{ x|safe }}` marks trusted HTML.
//!   Escaping makes text safe inside HTML elements and quoted attributes
//!   only; a value placed in a URL, in JavaScript or in CSS needs the
//!   right encoding for that place (`|urlencode`, `|tojson`).
//!
//! Templates cannot call Spine functions, read other files, or run
//! anything: they see only the data they are given.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use minijinja::{AutoEscape, Environment, ErrorKind, UndefinedBehavior};
use spine::native::{Ctx, Library, NativeError};
use spine::value::Value;

use crate::json::to_json;

type Result = std::result::Result<Value, NativeError>;

fn fail(msg: impl Into<String>) -> NativeError {
    NativeError::new("template", msg)
}

fn text(v: &Value) -> &str {
    match v {
        Value::Str(s) => s,
        other => unreachable!("expected a string, got a {}", other.type_name()),
    }
}

/// The run's template environment: its folder, and the templates loaded
/// from it (reloaded when a file changes).
#[derive(Default)]
struct Templates {
    env: Option<Arc<Environment<'static>>>,
}

/// `root/name`, or `None` for a name with a part that starts with a dot
/// (`..` included) or holds a backslash, as MiniJinja's own loader does.
fn safe_join(root: &Path, name: &str) -> Option<PathBuf> {
    let mut path = root.to_path_buf();
    for part in name.split('/') {
        if part.is_empty() || part.starts_with('.') || part.contains('\\') {
            return None;
        }
        path.push(part);
    }
    Some(path)
}

/// Load `name` from `root`, refusing names that leave it.
fn load(
    root: &Path,
    name: &str,
) -> std::result::Result<Option<minijinja::TemplateSource>, minijinja::Error> {
    let Some(path) = safe_join(root, name) else {
        return Err(minijinja::Error::new(
            ErrorKind::InvalidOperation,
            format!("the template name {name:?} is not allowed"),
        ));
    };
    let Ok(real) = path.canonicalize() else {
        return Ok(None); // missing: MiniJinja reports "template not found"
    };
    if !real.starts_with(root) {
        return Err(minijinja::Error::new(
            ErrorKind::InvalidOperation,
            format!("the template {name:?} is outside the template folder"),
        ));
    }
    // A changed file is read again on its next use.
    let stamp = file_stamp(&real);
    let source = std::fs::read_to_string(&real).map_err(|e| {
        minijinja::Error::new(ErrorKind::InvalidOperation, "cannot read the template")
            .with_source(e)
    })?;
    Ok(Some(
        minijinja::TemplateSource::new(source)
            .with_uptodate_check(move || file_stamp(&real) == stamp),
    ))
}

fn file_stamp(path: &Path) -> Option<(std::time::SystemTime, u64)> {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

fn environment(root: Option<PathBuf>) -> Environment<'static> {
    let mut env = Environment::new();
    env.set_undefined_behavior(UndefinedBehavior::SemiStrict);
    env.set_auto_escape_callback(|name| {
        let html = [".html", ".htm", ".xml", ".svg"];
        if name == "<string>" || html.iter().any(|ext| name.ends_with(ext)) {
            AutoEscape::Html
        } else {
            AutoEscape::None
        }
    });
    if let Some(root) = root {
        env.set_loader(move |name| load(&root, name));
    }
    env
}

/// The data as a template value. Values with no JSON form (channels,
/// handles) cannot go into a template.
fn context(v: &Value) -> std::result::Result<minijinja::Value, NativeError> {
    let j = to_json(v).map_err(|e| fail(format!("this data cannot go into a template: {e}")))?;
    Ok(from_json(&j))
}

fn from_json(j: &serde_json::Value) -> minijinja::Value {
    use serde_json::Value as J;
    match j {
        J::Null => minijinja::Value::from(()),
        J::Bool(b) => minijinja::Value::from(*b),
        J::Number(n) => match n.as_i64() {
            Some(i) => minijinja::Value::from(i),
            None => minijinja::Value::from(n.as_f64().unwrap_or(f64::NAN)),
        },
        J::String(s) => minijinja::Value::from(s.as_str()),
        J::Array(items) => minijinja::Value::from(items.iter().map(from_json).collect::<Vec<_>>()),
        J::Object(map) => {
            minijinja::Value::from_pairs(map.iter().map(|(k, v)| (k.as_str(), from_json(v))))
        }
    }
}

/// A MiniJinja error as one message with the template name and line.
fn describe(e: &minijinja::Error) -> String {
    let mut msg = match (e.name(), e.line()) {
        (Some(name), Some(line)) => format!("{name}, line {line}: {}", e.kind()),
        (Some(name), None) => format!("{name}: {}", e.kind()),
        _ => e.kind().to_string(),
    };
    if let Some(detail) = e.detail() {
        msg.push_str(": ");
        msg.push_str(detail);
    }
    let mut source = std::error::Error::source(e);
    while let Some(s) = source {
        msg.push_str(": ");
        msg.push_str(&s.to_string());
        source = s.source();
    }
    msg
}

fn template_dir(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    let dir = text(&args[0]);
    let root = Path::new(dir)
        .canonicalize()
        .map_err(|e| fail(format!("template_dir: cannot use {dir}: {e}")))?;
    if !root.is_dir() {
        return Err(fail(format!("template_dir: {dir} is not a folder")));
    }
    let env = Arc::new(environment(Some(root)));
    ctx.with_state::<Templates, _>(|t| t.env = Some(env));
    Ok(Value::Bool(false))
}

fn render(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    let name = text(&args[0]);
    let Some(env) = ctx.with_state::<Templates, _>(|t| t.env.clone()) else {
        return Err(fail(format!(
            "render {name:?}: call template_dir first, to say where templates are"
        )));
    };
    let data = context(&args[1])?;
    let tmpl = env.get_template(name).map_err(|e| fail(describe(&e)))?;
    let out = tmpl.render(data).map_err(|e| fail(describe(&e)))?;
    Ok(Value::Str(out.into()))
}

fn render_string(ctx: &mut Ctx, args: Vec<Value>) -> Result {
    // Includes and `extends` in a string template use the template folder,
    // if the program set one.
    let env = ctx
        .with_state::<Templates, _>(|t| t.env.clone())
        .unwrap_or_else(|| Arc::new(environment(None)));
    let data = context(&args[1])?;
    let out = env
        .render_named_str("<string>", text(&args[0]), data)
        .map_err(|e| fail(describe(&e)))?;
    Ok(Value::Str(out.into()))
}

pub fn add(lib: &mut Library) {
    lib.func("template_dir(path string)", template_dir)
        .func("render(name string, data T) string", render)
        .func("render_string(source string, data T) string", render_string);
}
