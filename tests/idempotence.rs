use std::fs;
use std::path::Path;

use pretty_assertions::assert_eq;
use refine::apply::apply_edits;
use refine::rules::rules;

fn run_rules(source: &str) -> String {
    let ast = syn::parse_file(source).expect("fixture must parse");
    let mut edits = Vec::new();
    for rule in rules() {
        edits.extend(rule.apply(source, &ast));
    }
    apply_edits(source, edits).expect("apply_edits must succeed")
}

fn expected_files(dir: &Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut entries: Vec<_> = fs::read_dir(dir)
        .expect("fixture dir must exist")
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .map(|s| s.ends_with(".expected.rs"))
                .unwrap_or(false)
        })
        .collect();
    entries.sort();
    for path in entries {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let content = fs::read_to_string(&path).expect("read expected");
        out.push((name, content));
    }
    out
}

#[test]
fn expected_outputs_are_idempotent() {
    let dir = Path::new("tests/fixtures/blank_line_before_comment");
    let files = expected_files(dir);
    assert!(!files.is_empty(), "no fixtures in {}", dir.display());
    for (name, content) in files {
        let once = run_rules(&content);
        assert_eq!(once, content, "fixture {name} not idempotent on first pass");
        let twice = run_rules(&once);
        assert_eq!(twice, content, "fixture {name} not idempotent on second pass");
    }
}
