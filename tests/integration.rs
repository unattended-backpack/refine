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

fn fixture_pairs(dir: &Path) -> Vec<(String, String, String)> {
    let mut pairs = Vec::new();
    let mut entries: Vec<_> = fs::read_dir(dir)
        .expect("fixture dir must exist")
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .map(|s| s.ends_with(".input.rs"))
                .unwrap_or(false)
        })
        .collect();
    entries.sort();
    for input_path in entries {
        let name = input_path
            .file_name()
            .unwrap()
            .to_string_lossy()
            .trim_end_matches(".input.rs")
            .to_string();
        let expected_path = input_path.with_file_name(format!("{name}.expected.rs"));
        let input = fs::read_to_string(&input_path).expect("read input");
        let expected = fs::read_to_string(&expected_path).expect("read expected");
        pairs.push((name, input, expected));
    }
    pairs
}

#[test]
fn blank_line_before_comment_fixtures() {
    let dir = Path::new("tests/fixtures/blank_line_before_comment");
    let pairs = fixture_pairs(dir);
    assert!(!pairs.is_empty(), "no fixtures found in {}", dir.display());
    for (name, input, expected) in pairs {
        let got = run_rules(&input);
        assert_eq!(got, expected, "fixture {name} output mismatch");
    }
}
