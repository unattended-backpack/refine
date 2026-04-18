use std::path::PathBuf;

use anyhow::{Context, Result};

pub fn discover_workspace() -> Result<Vec<PathBuf>> {
    let metadata = cargo_metadata::MetadataCommand::new()
        .no_deps()
        .exec()
        .context("failed to run `cargo metadata`; are you inside a Cargo workspace?")?;

    let mut roots: Vec<PathBuf> = metadata
        .workspace_members
        .iter()
        .filter_map(|id| metadata.packages.iter().find(|p| &p.id == id))
        .map(|pkg| PathBuf::from(pkg.manifest_path.parent().unwrap().as_std_path()))
        .collect();
    roots.sort();
    roots.dedup();

    if roots.is_empty() {
        return Ok(Vec::new());
    }

    // test
    let mut builder = ignore::WalkBuilder::new(&roots[0]);
    for r in &roots[1..] {
        builder.add(r);
    }
    builder.standard_filters(true);
    builder.add_custom_ignore_filename(".refine_ignore");

    let mut out = Vec::new();
    for entry in builder.build() {
        let entry = entry.context("walking workspace")?;
        let path = entry.path();
        if path.is_file() && path.extension().map(|e| e == "rs").unwrap_or(false) {
            out.push(path.to_path_buf());
        }
    }

    let mut canonical: Vec<(PathBuf, PathBuf)> = out
        .into_iter()
        .map(|p| (p.canonicalize().unwrap_or_else(|_| p.clone()), p))
        .collect();
    canonical.sort_by(|a, b| a.0.cmp(&b.0));
    canonical.dedup_by(|a, b| a.0 == b.0);
    Ok(canonical.into_iter().map(|(_, p)| p).collect())
}
