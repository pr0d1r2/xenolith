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

    let version_source = manifest
        .split_once("[workspace.package]")
        .and_then(|(_, contents)| {
            contents
                .split_once("[package]")
                .map(|(contents, _)| contents)
        })
        .or_else(|| {
            manifest
                .split_once("[package]")
                .map(|(_, contents)| contents)
        })
        .unwrap_or_else(|| panic!("Cargo.toml is missing the package version section"));
    let version = version_source
        .lines()
        .find_map(|line| line.trim().strip_prefix("version = \"")?.strip_suffix('"'))
        .unwrap_or_else(|| panic!("Cargo.toml is missing the package version"));
    let minimum = (0, 2, 1);
    let mut parts = version.split('.');
    let parsed = (
        parts.next().and_then(|part| part.parse::<u64>().ok()),
        parts.next().and_then(|part| part.parse::<u64>().ok()),
        parts.next().and_then(|part| part.parse::<u64>().ok()),
        parts.next(),
    );
    assert!(
        parsed.0.is_some() && parsed.1.is_some() && parsed.2.is_some() && parsed.3.is_none(),
        "workspace version is not numeric major.minor.patch: {version}"
    );
    assert_eq!(
        (
            parsed.0.unwrap_or_default(),
            parsed.1.unwrap_or_default(),
            parsed.2.unwrap_or_default()
        ),
        minimum,
        "workspace version must remain the restored release 0.2.1"
    );
    assert!(changelog.contains(&format!("## [{version}] - ")));
}
