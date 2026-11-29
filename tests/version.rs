//! Regression coverage for the repository's release metadata.

use std::fs;

fn read(path: &str) -> String {
    match fs::read_to_string(path) {
        Ok(contents) => contents,
        Err(error) => panic!("failed to read {path}: {error}"),
    }
}

#[test]
fn repository_version_has_the_current_release_changelog() {
    let manifest = read("Cargo.toml");
    let changelog = read("CHANGELOG.md");

    assert!(manifest.contains("[workspace.package]\nversion = \"0.2.1\""));
    assert!(changelog.contains("## [0.2.1] - "));
}
