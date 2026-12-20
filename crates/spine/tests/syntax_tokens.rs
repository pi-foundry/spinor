//! The editor and highlighter files in `syntax/` are generated from
//! `syntax/spine.tokens.json`. These tests keep that file in step with the
//! lexer's keywords and the language's built-in functions.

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
fn every_keyword_is_in_the_token_file() {
    let json = tokens();
    let mut listed = Vec::new();
    for key in [
        "control",
        "declaration",
        "concurrency",
        "constants",
        "types",
    ] {
        listed.extend(array(&json, key));
    }
    let lexer: Vec<String> = spine::lexer::KEYWORDS
        .iter()
        .map(|(word, _)| word.to_string())
        .collect();
    assert_eq!(
        sorted(listed),
        sorted(lexer),
        "update syntax/spine.tokens.json, then run python3 syntax/generate.py"
    );
}

#[test]
fn every_builtin_is_in_the_token_file() {
    let listed = array(&tokens(), "builtins");
    let builtins: Vec<String> = spine::check::BUILTINS
        .iter()
        .map(|s| s.to_string())
        .collect();
    assert_eq!(
        sorted(listed),
        sorted(builtins),
        "update syntax/spine.tokens.json, then run python3 syntax/generate.py"
    );
}
