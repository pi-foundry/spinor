//! The editor and highlighter files in `syntax/` are generated from
//! `syntax/spine.tokens.json`. This test keeps its `stdlib` list in step
//! with the functions the standard library really has.

/// The strings in the JSON array under `key` (the token file is small and
/// regular, so a full JSON parser is not needed).
fn array(json: &str, key: &str) -> Vec<String> {
    let start = json
        .find(&format!("\"{key}\": ["))
        .unwrap_or_else(|| panic!("no `{key}` in spine.tokens.json"));
    let rest = &json[start + key.len() + 4..];
    let body = &rest[..rest.find(']').unwrap()];
    body.split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_string)
        .collect()
}

fn tokens() -> String {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../syntax/spine.tokens.json"
    );
    std::fs::read_to_string(path).expect("syntax/spine.tokens.json")
}

fn sorted(mut v: Vec<String>) -> Vec<String> {
    v.sort();
    v.dedup();
    v
}

#[test]
fn every_stdlib_constant_is_in_the_token_file() {
    let listed = array(&tokens(), "stdlib_constants");
    let constants = spine_stdlib::library().constant_names();
    assert_eq!(
        sorted(listed),
        sorted(constants),
        "update syntax/spine.tokens.json, then run python3 syntax/generate.py"
    );
}

#[test]
fn every_stdlib_function_is_in_the_token_file() {
    let listed = array(&tokens(), "stdlib");
    let functions = spine_stdlib::library().function_names();
    assert_eq!(
        sorted(listed),
        sorted(functions),
        "update syntax/spine.tokens.json, then run python3 syntax/generate.py"
    );
}
