//! Functions written in Rust that Spine programs call like their own: the
//! hook a standard library plugs into. A [`Library`] holds the functions,
//! with their Spine signatures, and a prelude of Spine code (structs, and
//! functions written in Spine). Everything in it is always in scope, and a
//! program cannot define a function or struct with the same name.
//!
//! ```
//! use spine::native::{Ctx, Library, NativeError};
//! use spine::value::Value;
//!
//! fn sqrt(_: &mut Ctx, args: Vec<Value>) -> Result<Value, NativeError> {
//!     let Value::Float(x) = args[0] else { unreachable!() };
//!     Ok(Value::Float(x.sqrt()))
//! }
//!
//! let mut lib = Library::new();
//! lib.func("sqrt(x float) float", sqrt);
//! let program = spine::compile_with("func main() { print(sqrt(2)); return; }", &lib);
//! assert!(program.is_ok());
//! ```

use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::ast::{Program, Type};
use crate::input::Input;
use crate::interp::{Output, RuntimeError};
use crate::value::{StructInfo, Value};

/// A failure in a stdlib function. The program sees it as a thrown
/// `Error{area: area, msg: msg}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeError {
    pub area: String,
    pub msg: String,
}

impl NativeError {
    pub fn new(area: &str, msg: impl Into<String>) -> NativeError {
        NativeError {
            area: area.into(),
            msg: msg.into(),
        }
    }
}

/// What a stdlib function may use while it runs.
pub struct Ctx<'a> {
    pub(crate) out: &'a Output,
    pub(crate) input: &'a Input,
    pub(crate) structs: &'a HashMap<String, (Arc<StructInfo>, Vec<Type>)>,
    /// Values to store into the variables passed as `&` arguments, by
    /// argument position.
    pub(crate) outs: Vec<Option<Value>>,
    pub(crate) args: &'a [String],
    pub(crate) state: &'a State,
    pub(crate) ret: Option<&'a Type>,
    /// Runs a Spine function value, for stdlib functions such as `map`.
    pub(crate) caller: Option<&'a Caller<'a>>,
    /// What a function value threw inside `call`, passed on unchanged.
    pub(crate) pending: Option<RuntimeError>,
}

/// Runs a Spine function value with its arguments.
pub(crate) type Caller<'a> = dyn Fn(&Value, Vec<Value>) -> Result<Value, RuntimeError> + 'a;

/// Per-run state of stdlib functions, one value per Rust type.
pub(crate) type State = Mutex<HashMap<TypeId, Box<dyn Any + Send>>>;

/// The panic payload that `Ctx::exit` sends up to `run_with`.
pub(crate) struct ExitRequest(pub(crate) i32);

impl Ctx<'_> {
    /// Call a function value (a `func(...)` argument) with `args`. What
    /// the Spine code throws goes on to the program unchanged when this
    /// stdlib function returns the error it gets.
    pub fn call(&mut self, func: &Value, args: Vec<Value>) -> Result<Value, NativeError> {
        let Some(caller) = self.caller else {
            return Err(NativeError::new(
                "native",
                "function values cannot be called here",
            ));
        };
        match caller(func, args) {
            Ok(v) => Ok(v),
            Err(e) => {
                let (area, msg) = match e.thrown.as_ref().map(|t| &t.value) {
                    Some(Value::Struct(_, fields)) if fields.len() == 2 => {
                        (fields[0].to_string(), fields[1].to_string())
                    }
                    _ => ("native".to_string(), e.msg.clone()),
                };
                self.pending = Some(e);
                Err(NativeError { area, msg })
            }
        }
    }

    /// Where `print` writes (standard output, or a test's buffer).
    pub fn out(&self) -> &Output {
        self.out
    }

    /// Where `scanf` and `getchar` read (standard input, or a test's text).
    pub fn input(&self) -> &Input {
        self.input
    }

    /// Store `value` into the variable given as argument `index`, which
    /// must be one of the signature's `&` parameters. The interpreter does
    /// the store when the function returns.
    ///
    /// For a fixed `&` parameter (`sort(xs &list T)`), the interpreter
    /// moves the value out of the variable for the call, so changing it
    /// costs no copy. The function must store a value back, also when it
    /// fails.
    pub fn store(&mut self, index: usize, value: Value) {
        if let Some(slot) = self.outs.get_mut(index) {
            *slot = Some(value);
        }
    }

    /// The result type of this call, as the checker worked it out from the
    /// arguments: `sum` of a `list float` gives `float`, even for an empty
    /// list.
    pub fn ret_type(&self) -> Option<&Type> {
        self.ret
    }

    /// The program's command-line arguments, its own name first (C's
    /// `argv`).
    pub fn args(&self) -> &[String] {
        self.args
    }

    /// Run `f` on this run's value of type `T` (made with `Default` on
    /// first use), such as the seed of `rand`. Each run has its own, and
    /// all spins of a run share it.
    pub fn with_state<T: Default + Send + 'static, R>(&self, f: impl FnOnce(&mut T) -> R) -> R {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let value = state
            .entry(TypeId::of::<T>())
            .or_insert_with(|| Box::new(T::default()));
        f(value
            .downcast_mut::<T>()
            .expect("state is keyed by its type"))
    }

    /// End the whole program now with an exit code, as C's `exit` does.
    /// No `catch` can stop it; `run_with` returns [`crate::RunError::Exit`].
    pub fn exit(&self, code: i32) -> ! {
        std::panic::resume_unwind(Box::new(ExitRequest(code)))
    }

    /// A value of a struct from the prelude, with its fields in order.
    pub fn new_struct(&self, name: &str, fields: Vec<Value>) -> Value {
        let (info, _) = &self.structs[name];
        Value::Struct(Arc::clone(info), fields)
    }

    /// A struct type of the program or the prelude: its field names and
    /// field types, in order. `None` for a name that is not a struct.
    pub fn struct_type(&self, name: &str) -> Option<(&Arc<StructInfo>, &[Type])> {
        self.structs
            .get(name)
            .map(|(info, types)| (info, types.as_slice()))
    }

    /// The zero value of `ty`, as a variable declared without a value gets
    /// it, or `None` for a type that has none (a channel, a handle, or a
    /// struct holding one).
    pub fn zero(&self, ty: &Type) -> Option<Value> {
        Some(match ty {
            Type::Int => Value::Int(0),
            Type::Float => Value::Float(0.0),
            Type::Char => Value::Char('\0'),
            Type::Bool => Value::Bool(false),
            Type::Str => Value::Str("".into()),
            Type::Optional(_) | Type::Nil => Value::Nil,
            Type::List(_) => Value::List(Arc::default()),
            Type::Dict(..) => Value::Dict(Arc::default()),
            Type::Set(_) => Value::Set(Arc::default()),
            Type::Tuple(items) => {
                Value::Tuple(items.iter().map(|t| self.zero(t)).collect::<Option<_>>()?)
            }
            Type::Struct(name) => {
                let (info, types) = self.structs.get(name)?;
                let fields = types.iter().map(|t| self.zero(t)).collect::<Option<_>>()?;
                Value::Struct(Arc::clone(info), fields)
            }
            Type::Chan(_) | Type::Var(_) | Type::Any | Type::Func(..) => return None,
        })
    }
}

/// A stdlib function: it gets its arguments already checked and converted
/// to the signature's types, and gives back a value (anything, for a
/// function with no result).
pub type NativeFn = fn(&mut Ctx<'_>, Vec<Value>) -> Result<Value, NativeError>;

/// What the checker knows about one argument of a call.
#[derive(Debug, Clone, PartialEq)]
pub struct ArgInfo {
    pub ty: Type,
    /// The text, when the argument is a string literal (a format string).
    pub literal: Option<String>,
}

/// An extra compile-time check for a call, given its arguments (for
/// example: `sum` needs numbers, `printf`'s format must suit its values).
/// `Err` holds the message.
pub type NativeCheck = fn(&[ArgInfo]) -> Result<(), String>;

/// A parsed signature: parameter types, an optional `...` parameter that
/// takes the rest, and the result type. Types may hold variables (`T`).
#[derive(Debug, Clone, PartialEq)]
pub struct Signature {
    pub name: String,
    pub params: Vec<Type>,
    pub variadic: Option<Type>,
    /// `xs &list T`: the function changes this argument, a variable, in
    /// place (as `sort` does). One flag per parameter.
    pub out_params: Vec<bool>,
    /// `...&any`: the `...` arguments are variables the function stores
    /// into (as `scanf` does). A call may write `&x` or plain `x`, so C
    /// lines paste unchanged.
    pub variadic_out: bool,
    pub ret: Option<Type>,
}

#[derive(Clone)]
pub struct Native {
    pub sig: Signature,
    /// The signature as the library wrote it, with parameter names, for
    /// documentation.
    pub text: String,
    pub func: NativeFn,
    pub check: Option<NativeCheck>,
}

/// A standard library: stdlib functions and a Spine prelude.
#[derive(Clone, Default)]
pub struct Library {
    pub(crate) natives: HashMap<String, Native>,
    pub(crate) prelude: Program,
    /// Handle types, such as `File`: values only the library's functions
    /// make, with no fields and no zero value.
    pub(crate) handles: std::collections::BTreeSet<String>,
    /// Constants the library gives every program, such as `EOF` or
    /// `stdin`, made once per run before `main`.
    pub(crate) constants: Vec<NativeConst>,
}

/// Makes a library constant's value at the start of a run.
pub type ConstFn = fn(&mut Ctx<'_>) -> Value;

#[derive(Clone)]
pub struct NativeConst {
    pub name: String,
    pub ty: Type,
    pub init: ConstFn,
}

impl Library {
    /// An empty library: only the language's own built-ins.
    pub fn new() -> Library {
        Library::default()
    }

    /// Add a function. `sig` is its Spine signature without `func`, such as
    /// `"pow(x float, y float) float"`. Panics on a bad signature, which is
    /// a bug in the library, not in a program.
    pub fn func(&mut self, sig: &str, func: NativeFn) -> &mut Library {
        self.func_checked(sig, func, None)
    }

    /// Like [`Library::func`], with an extra check on the argument types.
    pub fn func_checked(
        &mut self,
        sig: &str,
        func: NativeFn,
        check: Option<NativeCheck>,
    ) -> &mut Library {
        let text = sig.split_whitespace().collect::<Vec<_>>().join(" ");
        let sig = crate::parser::parse_signature(sig)
            .unwrap_or_else(|e| panic!("bad stdlib signature `{sig}`: {e}"));
        let name = sig.name.clone();
        let old = self.natives.insert(
            name.clone(),
            Native {
                sig,
                text,
                func,
                check,
            },
        );
        assert!(old.is_none(), "stdlib function `{name}` is defined twice");
        self
    }

    /// Add Spine code: structs and functions every program can use.
    /// Panics if it does not parse.
    pub fn prelude(&mut self, src: &str) -> &mut Library {
        let program =
            crate::parser::parse(src).unwrap_or_else(|e| panic!("bad stdlib prelude: {e}"));
        self.prelude.structs.extend(program.structs);
        self.prelude.functions.extend(program.functions);
        self.prelude.globals.extend(program.globals);
        self
    }

    /// Add a constant every program can read, declared as Spine writes a
    /// variable (`"int EOF"`, `"File stdin"`); `init` makes its value once
    /// per run, before `main`. A library constant may have a lowercase
    /// name, as C's `stdin` does; a program's own constants are written in
    /// capitals. Constants written in Spine can also go in the prelude:
    /// `float M_PI = 3.14159;`.
    pub fn constant(&mut self, decl: &str, init: ConstFn) -> &mut Library {
        let (ty, name) = crate::parser::parse_declaration(decl)
            .unwrap_or_else(|e| panic!("bad stdlib constant `{decl}`: {e}"));
        self.constants.push(NativeConst { name, ty, init });
        self
    }

    /// The names of every constant the library adds, sorted.
    pub fn constant_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .constants
            .iter()
            .map(|c| c.name.clone())
            .chain(self.prelude.globals.iter().map(|g| g.name.clone()))
            .collect();
        names.sort();
        names
    }

    /// Declare a handle type, such as `File`: programs can name it, pass
    /// it around and compare it with `==`, but only the library's
    /// functions make one (as [`crate::value::Handle`] values of this
    /// kind). A variable of it needs a value, like a channel; use `File?`
    /// for one that may be empty.
    pub fn handle(&mut self, name: &str) -> &mut Library {
        self.handles.insert(name.to_string());
        self
    }

    /// The signature of every function the library adds, written as Spine
    /// declares it without `func` (`"pow(x float, y float) float"`), keyed
    /// and sorted by name. Documentation tools use it, so the reference
    /// shows the types the checker uses.
    pub fn signatures(&self) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = self
            .natives
            .iter()
            .map(|(name, n)| (name.clone(), n.text.clone()))
            .chain(self.prelude.functions.iter().map(|f| {
                let params: Vec<String> = f
                    .params
                    .iter()
                    .map(|p| format!("{} {}", p.name, p.ty))
                    .collect();
                let ret = f.ret.as_ref().map(|t| format!(" {t}")).unwrap_or_default();
                (
                    f.name.clone(),
                    format!("{}({}){ret}", f.name, params.join(", ")),
                )
            }))
            .collect();
        out.sort();
        out
    }

    /// Every struct the library's prelude declares, written as Spine
    /// declares it (`"struct Url { string scheme; int port; }"`), keyed and
    /// sorted by name, for documentation.
    pub fn struct_decls(&self) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = self
            .prelude
            .structs
            .iter()
            .map(|s| {
                let fields: Vec<String> =
                    s.fields.iter().map(|(n, t)| format!("{t} {n};")).collect();
                (
                    s.name.clone(),
                    format!("struct {} {{ {} }}", s.name, fields.join(" ")),
                )
            })
            .collect();
        out.sort();
        out
    }

    /// The handle types the library declares, such as `File`, sorted.
    pub fn handle_names(&self) -> Vec<String> {
        self.handles.iter().cloned().collect()
    }

    /// The names of every function the library adds, sorted.
    pub fn function_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .natives
            .keys()
            .cloned()
            .chain(self.prelude.functions.iter().map(|f| f.name.clone()))
            .collect();
        names.sort();
        names
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::Options;

    fn sum(_: &mut Ctx, args: Vec<Value>) -> Result<Value, NativeError> {
        let Value::List(items) = &args[0] else {
            unreachable!()
        };
        Ok(match items.first() {
            Some(Value::Float(_)) => Value::Float(
                items
                    .iter()
                    .map(|v| if let Value::Float(x) = v { *x } else { 0.0 })
                    .sum(),
            ),
            _ => Value::Int(
                items
                    .iter()
                    .map(|v| if let Value::Int(n) = v { *n } else { 0 })
                    .sum(),
            ),
        })
    }

    fn numbers(args: &[ArgInfo]) -> Result<(), String> {
        match &args[0].ty {
            Type::List(t) if matches!(**t, Type::Int | Type::Float) => Ok(()),
            other => Err(format!("`sum` needs a list of numbers, found a {other}")),
        }
    }

    fn count(_: &mut Ctx, args: Vec<Value>) -> Result<Value, NativeError> {
        Ok(Value::Int(args.len() as i64 - 1))
    }

    fn fail(_: &mut Ctx, args: Vec<Value>) -> Result<Value, NativeError> {
        Err(NativeError::new("test", format!("failed on {}", args[0])))
    }

    fn get(_: &mut Ctx, args: Vec<Value>) -> Result<Value, NativeError> {
        let Value::Dict(d) = &args[0] else {
            unreachable!()
        };
        Ok(d.get(&crate::value::Key(args[1].clone()))
            .cloned()
            .unwrap_or_else(|| args[2].clone()))
    }

    fn lib() -> Library {
        let mut lib = Library::new();
        lib.func_checked("sum(xs list T) T", sum, Some(numbers))
            .func("count(label string, rest ...any) int", count)
            .func("fail(x int)", fail)
            .func("get(d dict K V, key K, default V) V", get)
            .prelude("struct Pair { int a; int b; } func swap(p Pair) Pair { return Pair{a: p.b, b: p.a}; }");
        lib
    }

    fn errors(src: &str) -> Vec<String> {
        match crate::compile_with(src, &lib()) {
            Ok(_) => Vec::new(),
            Err(errors) => errors.into_iter().map(|e| e.msg).collect(),
        }
    }

    fn output(src: &str) -> String {
        let lib = lib();
        let program = crate::compile_with(src, &lib).unwrap_or_else(|e| panic!("{e:?}"));
        let buf = Arc::new(Mutex::new(Vec::<u8>::new()));
        let out: Output = buf.clone();
        let options = Options {
            workers: 1,
            ..Options::default()
        };
        crate::interp::run_with(&program, &lib, out, &options).unwrap();
        String::from_utf8(buf.lock().unwrap().clone()).unwrap()
    }

    #[test]
    fn generic_variadic_and_prelude_calls() {
        let src = r#"
            func main() {
                list float fs = [1, 2.5];
                dict string int d = {"a": 1};
                print(sum([1, 2, 3]), sum(fs), count("x", 1, "two", [3]), count("none"));
                print(get(d, "a", 0), get(d, "b", -1), swap(Pair{a: 1, b: 2}));
                spin count("in a spin");
                try {
                    fail(7);
                } catch (Error e) {
                    print(e.area, e.msg);
                }
                return;
            }"#;
        assert_eq!(
            output(src),
            "6 3.5 3 0\n1 -1 Pair{a: 2, b: 1}\ntest failed on 7\n"
        );
    }

    #[test]
    fn stdlib_calls_are_type_checked() {
        let call = |body: &str| errors(&format!("func main() {{ {body} return; }}"));
        assert_eq!(
            call(r#"print(sum(["a"]));"#),
            ["`sum` needs a list of numbers, found a list string"]
        );
        assert_eq!(
            call(r#"dict string int d; print(get(d, 1, 0));"#),
            ["expected a string, found an int"]
        );
        assert_eq!(
            call(r#"print(sum(1));"#),
            ["`sum` needs a list T here, found an int"]
        );
        assert_eq!(
            call("count();"),
            ["`count` takes at least 1 argument(s), got 0"]
        );
        assert_eq!(
            call("int x = fail(1);"),
            ["expected an int, but this call returns nothing"]
        );
        assert_eq!(
            errors(
                "func sum(x int) int { return x; } struct Pair { int x; } func main() { return; }"
            ),
            ["`sum` is a stdlib function", "`Pair` is a stdlib struct"]
        );
    }
}
