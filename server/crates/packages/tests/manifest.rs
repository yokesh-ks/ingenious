use packages::{parse_manifest, FieldError, ManifestError, Problem};
use serde_json::{json, Value};

fn valid() -> Value {
    json!({
        "name": "@ingenious/agent-ui-core",
        "id": "dev.ingenious.agent-ui-core",
        "version": "1.2.3",
        "description": "Headless agent UI state",
        "author": "Ingenious",
        "license": "Apache-2.0",
        "capabilities": ["agent-ui", "ui"],
        "permissions": ["network"],
        "dependencies": { "dev.ingenious.dot-matrix": "^1.0" },
        "entrypoints": { "main": "dist/index.js" },
        "compatibility": { "ingenious": ">=2.0.0, <3.0.0" },
        "integrity": "sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU="
    })
}

fn errors(manifest: &Value) -> Vec<FieldError> {
    parse_manifest(&manifest.to_string())
        .expect_err("manifest should be refused")
        .fields()
        .to_vec()
}

fn with(key: &str, value: Value) -> Value {
    let mut m = valid();
    m[key] = value;
    m
}

#[test]
fn a_complete_manifest_parses() {
    let m = parse_manifest(&valid().to_string()).unwrap();
    assert_eq!(m.id, "dev.ingenious.agent-ui-core");
    assert_eq!(m.version.to_string(), "1.2.3");
    assert_eq!(m.capabilities, ["agent-ui", "ui"]);
    assert!(m.compatibility.matches(&"2.4.0".parse().unwrap()));
    assert!(!m.compatibility.matches(&"3.0.0".parse().unwrap()));
    assert!(m.dependencies["dev.ingenious.dot-matrix"].matches(&"1.9.0".parse().unwrap()));
    assert_eq!(m.entrypoints["main"], "dist/index.js");
}

#[test]
fn every_missing_field_is_named() {
    let mut m = valid();
    let object = m.as_object_mut().unwrap();
    object.remove("license");
    object.remove("integrity");
    let fields: Vec<_> = errors(&m)
        .into_iter()
        .map(|e| (e.field, e.problem))
        .collect();
    assert_eq!(
        fields,
        [
            ("license".to_string(), Problem::Missing),
            ("integrity".to_string(), Problem::Missing),
        ]
    );
}

#[test]
fn an_invalid_version_names_the_field() {
    let errs = errors(&with("version", json!("1.2")));
    assert_eq!(errs.len(), 1);
    assert_eq!(errs[0].field, "version");
    assert!(errs[0]
        .to_string()
        .starts_with("version: `1.2` is not a SemVer version"));
}

#[test]
fn an_unknown_capability_names_the_entry() {
    let errs = errors(&with("capabilities", json!(["tool", "teleport"])));
    assert_eq!(
        errs,
        [FieldError {
            field: "capabilities[1]".into(),
            problem: Problem::UnknownCapability("teleport".into()),
        }]
    );
}

#[test]
fn permissions_must_be_known_and_listed_once() {
    let errs = errors(&with("permissions", json!(["shell", "shell", "root"])));
    let problems: Vec<_> = errs.iter().map(|e| e.problem.clone()).collect();
    assert_eq!(
        problems,
        [
            Problem::Duplicate("shell".into()),
            Problem::UnknownPermission("root".into()),
        ]
    );
}

#[test]
fn dependency_ranges_and_ids_are_checked() {
    let errs = errors(&with(
        "dependencies",
        json!({ "dev.ok.pkg": "not a range", "NoDots": "^1" }),
    ));
    let fields: Vec<_> = errs.iter().map(|e| e.field.as_str()).collect();
    assert_eq!(fields, ["dependencies.NoDots", "dependencies.dev.ok.pkg"]);
}

#[test]
fn entrypoints_stay_inside_the_package() {
    for path in ["/etc/passwd", "../outside.js", "C:\\x.js"] {
        let errs = errors(&with("entrypoints", json!({ "main": path })));
        assert_eq!(errs[0].field, "entrypoints.main", "{path}");
    }
    assert_eq!(
        errors(&with("entrypoints", json!({})))[0].problem,
        Problem::Empty
    );
}

#[test]
fn names_ids_integrity_and_compatibility_have_a_form() {
    assert_eq!(errors(&with("name", json!("Bad Name")))[0].field, "name");
    assert_eq!(errors(&with("id", json!("nodots")))[0].field, "id");
    assert_eq!(
        errors(&with("integrity", json!("md5-abc")))[0].field,
        "integrity"
    );
    assert_eq!(
        errors(&with("compatibility", json!({})))[0],
        FieldError {
            field: "compatibility.ingenious".into(),
            problem: Problem::Missing
        }
    );
    assert_eq!(
        errors(&with("description", json!(3)))[0].problem,
        Problem::WrongType("a string")
    );
}

#[test]
fn text_that_is_not_an_object_is_refused() {
    assert!(matches!(parse_manifest("{"), Err(ManifestError::Json(_))));
    assert_eq!(parse_manifest("[]"), Err(ManifestError::NotAnObject));
}

#[test]
fn the_error_message_lists_every_problem() {
    let err = parse_manifest(&with("version", json!("x")).to_string()).unwrap_err();
    let text = err.to_string();
    assert!(
        text.starts_with("ingenious.package.json is invalid:\n- version: "),
        "{text}"
    );
}

#[test]
fn patterns_are_optional_and_their_files_stay_inside_the_package() {
    let m = parse_manifest(&valid().to_string()).unwrap();
    assert!(m.patterns.is_empty());

    let m = parse_manifest(
        &with(
            "patterns",
            json!({ "dot-matrix": ["src/dot_matrix.rs", "tests/dot_matrix.rs"] }),
        )
        .to_string(),
    )
    .unwrap();
    assert_eq!(
        m.patterns["dot-matrix"],
        ["src/dot_matrix.rs", "tests/dot_matrix.rs"]
    );

    let fields: Vec<_> = errors(&with(
        "patterns",
        json!({
            "Dots": ["a.rs"],
            "empty": [],
            "escape": ["../a.rs", "a.rs", "a.rs"]
        }),
    ))
    .into_iter()
    .map(|e| e.field)
    .collect();
    assert_eq!(
        fields,
        [
            "patterns.Dots",
            "patterns.empty",
            "patterns.escape[0]",
            "patterns.escape[2]"
        ]
    );
}
