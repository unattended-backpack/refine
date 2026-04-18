pub mod apply;
pub mod rules;
pub mod walk;

use anyhow::{Context, Result};

pub use rules::{rules, Rule};

#[derive(Debug, Clone)]
pub struct Edit {
    pub range: std::ops::Range<usize>,
    pub replacement: String,
}

pub fn format_rust(source: &str) -> Result<String> {
    format_rust_with_rules(source, &[])
}

pub fn format_rust_with_rules(source: &str, only_rules: &[String]) -> Result<String> {
    let ast: syn::File = syn::parse_file(source).context("failed to parse Rust source")?;

    let active: Vec<Box<dyn Rule>> = if only_rules.is_empty() {
        rules()
    } else {
        rules()
            .into_iter()
            .filter(|r| only_rules.iter().any(|n| n == r.name()))
            .collect()
    };

    if !only_rules.is_empty() && active.is_empty() {
        anyhow::bail!("no rules matched --rule filter: {:?}", only_rules);
    }

    let mut edits = Vec::new();
    for rule in &active {
        edits.extend(rule.apply(source, &ast));
    }

    apply::apply_edits(source, edits)
}
