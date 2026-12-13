//! Identify a Cargo package, workspace and configured toolchain using read-only project data.

use glob::{MatchOptions, Pattern};
use nanobug_plugin_sdk::language::ProjectAncestors;
use serde::Deserialize;
pub(super) mod formatter;

/// The Cargo fields needed for editor discovery.
#[derive(Default, Deserialize)]
struct Manifest {
    /// Cargo package at this manifest, absent for virtual workspaces.
    package: Option<Package>,
    /// Workspace configuration, if this is a root manifest.
    workspace: Option<Workspace>,
}

/// Crate identification and explicit workspace override.
#[derive(Deserialize)]
struct Package {
    /// Name displayed by Cargo.
    name: String,
    /// Optional path to the workspace relative to the package directory.
    workspace: Option<String>,
}

/// Paths that determine whether a nested package belongs to a workspace.
#[derive(Default, Deserialize)]
struct Workspace {
    #[serde(default)]
    members: Vec<String>,
    #[serde(default)]
    exclude: Vec<String>,
}

/// The `[toolchain]` table used by rustup overrides.
#[derive(Deserialize)]
struct ToolchainFile {
    /// Rustup's override table.
    toolchain: Toolchain,
}

/// A named Rust channel or a local toolchain path.
#[derive(Deserialize)]
struct Toolchain {
    /// Selected channel or named toolchain.
    channel: Option<String>,
    /// Absolute path to a custom toolchain.
    path: Option<String>,
}

/// Render Cargo information for the active path from the host's authorized ancestor `data`.
pub(super) fn describe(data: ProjectAncestors) -> String {
    let mut manifests = Vec::new();
    let mut invalid = None;
    for file in &data.files {
        if file.path.rsplit('/').next() != Some("Cargo.toml") {
            continue;
        }
        match toml::from_str::<Manifest>(&file.text) {
            Ok(manifest) => manifests.push((directory(&file.path), manifest)),
            Err(_) if invalid.is_none() => invalid = Some(file.path.as_str()),
            Err(_) => {}
        }
    }
    let toolchain = data
        .files
        .iter()
        .find(|file| {
            file.path
                .rsplit('/')
                .next()
                .is_some_and(|name| matches!(name, "rust-toolchain" | "rust-toolchain.toml"))
        })
        .and_then(|file| {
            let name = file.path.rsplit('/').next()?;
            let channel = match toml::from_str::<ToolchainFile>(&file.text) {
                Ok(config) => config.toolchain.channel.or(config.toolchain.path)?,
                Err(_)
                    if name == "rust-toolchain"
                        && file.text.trim().bytes().all(|byte| {
                            byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.')
                        }) =>
                {
                    file.text.trim().to_owned()
                }
                Err(_) => return None,
            };
            (!channel.is_empty() && !channel.chars().any(char::is_control))
                .then(|| format!("{channel} ({})", file.path))
        });

    let mut parts = Vec::new();
    if let Some((dir, manifest)) = manifests.first() {
        if let Some(package) = &manifest.package {
            parts.push(format!("Crate {} ({})", package.name, manifest_path(dir)));
        }
        let workspace = if manifest.workspace.is_some() {
            Some(*dir)
        } else {
            manifests.iter().skip(1).find_map(|(root, parent)| {
                let workspace = parent.workspace.as_ref()?;
                let package = manifest.package.as_ref()?;
                if let Some(path) = package.workspace.as_deref() {
                    return (resolve_relative(dir, path).as_deref() == Some(*root))
                        .then_some(*root);
                }
                let member = if root.is_empty() {
                    *dir
                } else {
                    dir.strip_prefix(root)?.strip_prefix('/')?
                };
                (matches(&workspace.members, member) && !matches(&workspace.exclude, member))
                    .then_some(*root)
            })
        };
        if let Some(root) = workspace {
            parts.push(format!("Workspace {}", manifest_path(root)));
        } else if let Some(path) = manifest
            .package
            .as_ref()
            .and_then(|package| package.workspace.as_ref())
        {
            parts.push(format!("Workspace path {path}"));
        }
    }
    if let Some(path) = invalid {
        parts.push(format!("Invalid Cargo manifest {path}"));
    }
    if parts.is_empty() {
        parts.push(
            if data
                .document
                .as_ref()
                .is_some_and(|path| path.to_ascii_lowercase().ends_with(".rs"))
            {
                "Standalone Rust file".into()
            } else {
                "No Cargo manifest in the opened project".into()
            },
        );
    }
    if let Some(toolchain) = toolchain {
        parts.push(format!("Toolchain {toolchain}"));
    }
    parts.join(" · ")
}

/// Return the directory portion of a project-relative `path`.
fn directory(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}

/// Name the manifest in the given project-relative directory.
fn manifest_path(dir: &str) -> String {
    if dir.is_empty() {
        "Cargo.toml".into()
    } else {
        format!("{dir}/Cargo.toml")
    }
}

/// Evaluate Cargo-style workspace globs against the slash-delimited member directory.
fn matches(patterns: &[String], member: &str) -> bool {
    let options = MatchOptions {
        require_literal_separator: true,
        ..MatchOptions::new()
    };
    patterns.iter().any(|pattern| {
        let pattern = pattern
            .strip_prefix("./")
            .unwrap_or(pattern)
            .trim_end_matches('/');
        Pattern::new(pattern).is_ok_and(|pattern| pattern.matches_with(member, options))
    })
}

/// Resolve the configured workspace `path` relative to `dir` within the opened project.
fn resolve_relative(dir: &str, path: &str) -> Option<String> {
    if path.starts_with(['/', '\\']) || path.contains(':') {
        return None;
    }
    let mut parts: Vec<_> = dir.split('/').filter(|part| !part.is_empty()).collect();
    for part in path.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            name => parts.push(name),
        }
    }
    Some(parts.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use nanobug_plugin_sdk::language::AncestorFile;

    /// Prepare project-relative fixtures in nearest-directory order.
    fn data(files: &[(&str, &str)]) -> ProjectAncestors {
        ProjectAncestors {
            document: Some("crates/demo/src/lib.rs".into()),
            files: files
                .iter()
                .map(|&(path, text)| AncestorFile {
                    path: path.into(),
                    text: text.into(),
                })
                .collect(),
        }
    }

    #[test]
    fn identifies_member_and_nearest_toolchain() {
        let description = describe(data(&[
            ("crates/demo/Cargo.toml", "[package]\nname = 'demo'"),
            (
                "crates/rust-toolchain.toml",
                "[toolchain]\nchannel = 'nightly'",
            ),
            ("Cargo.toml", "[workspace]\nmembers = ['crates/*']"),
            ("rust-toolchain", "stable\n"),
        ]));
        assert_eq!(
            description,
            "Crate demo (crates/demo/Cargo.toml) · Workspace Cargo.toml · Toolchain nightly (crates/rust-toolchain.toml)"
        );
    }

    #[test]
    fn toolchain_uses_the_first_nearest_file() {
        let description = describe(data(&[
            ("rust-toolchain", "stable\n"),
            ("rust-toolchain.toml", "[toolchain]\nchannel = 'nightly'"),
        ]));
        assert_eq!(
            description,
            "Standalone Rust file · Toolchain stable (rust-toolchain)"
        );
    }

    #[test]
    fn respects_exclusions_and_explicit_workspace_paths() {
        let root = (
            "Cargo.toml",
            "[workspace]\nmembers = ['crates/*']\nexclude = ['crates/demo']",
        );
        assert!(
            !describe(data(&[
                ("crates/demo/Cargo.toml", "[package]\nname = 'demo'"),
                root
            ]))
            .contains("Workspace")
        );
        let explicit = (
            "crates/demo/Cargo.toml",
            "[package]\nname = 'demo'\nworkspace = '../..'",
        );
        assert!(describe(data(&[explicit, root])).contains("Workspace Cargo.toml"));
        assert_eq!(describe(data(&[])), "Standalone Rust file");
    }
}
