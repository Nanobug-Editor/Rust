//! Cargo edition discovery runs entirely inside the Rust adapter.
use super::{directory, manifest_path, resolve_relative};
use nanobug_plugin_sdk::language::adapter::{FormatterFile, FormatterResolution as Reply, Request};
use serde_json::Value;

const PACKAGE: &str = "package";
const WORKSPACE: &str = "workspace";
const EXPLICIT: &str = "explicit";

pub(crate) fn resolve(input: Value) -> Reply {
    let Ok(Request::Formatter {
        directory,
        file,
        state,
    }) = serde_json::from_value(input)
    else {
        return error("Invalid formatter request");
    };
    match file {
        None => read(&directory, PACKAGE),
        Some(file) => inspect(file, state.as_str().unwrap_or_default()),
    }
}

fn error(message: impl Into<String>) -> Reply {
    Reply::Error {
        message: message.into(),
    }
}

fn read(dir: &str, step: &str) -> Reply {
    Reply::Read {
        path: manifest_path(dir),
        state: step.into(),
    }
}

fn parent(dir: &str, step: &str) -> Reply {
    if step == EXPLICIT || dir.is_empty() {
        return if step == PACKAGE {
            Reply::Ready { choice: None }
        } else {
            error("Missing workspace.package.edition in the open project")
        };
    }
    read(directory(dir), step)
}

fn edition(value: &str) -> Reply {
    match value {
        "2015" | "2018" | "2021" | "2024" => Reply::Ready {
            choice: Some(value.to_owned()),
        },
        _ => error("Unsupported Cargo edition"),
    }
}

fn workspace(doc: &toml::Value) -> Reply {
    match doc
        .get("workspace")
        .and_then(|v| v.get("package"))
        .and_then(|v| v.get("edition"))
        .and_then(toml::Value::as_str)
    {
        Some(value) => edition(value),
        None => error("Expected a string in workspace.package.edition"),
    }
}

fn inspect(file: FormatterFile, step: &str) -> Reply {
    let dir = directory(&file.path);
    let Some(text) = file.text else {
        return parent(dir, step);
    };
    let doc = match toml::from_str::<toml::Value>(&text) {
        Ok(doc) => doc,
        Err(_) => return error(format!("Invalid TOML in {}", file.path)),
    };
    if step == WORKSPACE || step == EXPLICIT {
        return if doc.get("workspace").is_some() {
            workspace(&doc)
        } else {
            parent(dir, step)
        };
    }
    let Some(package) = doc.get("package") else {
        return Reply::Ready { choice: None };
    };
    if !package.is_table() {
        return error("Expected a [package] table");
    }
    let Some(value) = package.get("edition") else {
        return edition("2015");
    };
    if let Some(value) = value.as_str() {
        return edition(value);
    }
    if value.get("workspace").and_then(toml::Value::as_bool) != Some(true) {
        return error("Expected a string or edition.workspace = true");
    }
    if let Some(path) = package.get("workspace") {
        return match path
            .as_str()
            .filter(|s| !s.is_empty())
            .and_then(|p| resolve_relative(dir, p))
        {
            Some(parent) if parent == dir => workspace(&doc),
            Some(parent) => read(&parent, EXPLICIT),
            None => error("Invalid workspace path or path outside the open project"),
        };
    }
    if doc.get("workspace").is_some() {
        workspace(&doc)
    } else {
        parent(dir, WORKSPACE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn run(files: &[(&str, &str)]) -> Result<Option<String>, String> {
        let mut input =
            json!({"hook":"formatter", "directory":"member/src", "file":null,"state":null});
        for _ in 0..8 {
            match resolve(input.clone()) {
                Reply::Ready { choice } => return Ok(choice),
                Reply::Error { message } => return Err(message),
                Reply::Read { path, state } => {
                    let text = files
                        .iter()
                        .find(|(name, _)| *name == path)
                        .map(|(_, text)| *text);
                    input["file"] = json!({"path":path,"text":text});
                    input["state"] = state;
                }
            }
        }
        panic!("formatter resolution loop");
    }

    const MEMBER: &str = "member/Cargo.toml";
    const INHERIT: &str = "[package]\nedition.workspace = true";
    const ROOT: &str = "[workspace.package]\nedition='2024'";

    #[test]
    fn package_or_default_does_not_inherit_implicitly() {
        assert_eq!(run(&[]), Ok(None));
        assert_eq!(run(&[("Cargo.toml", ROOT)]), Ok(None));
        assert_eq!(
            run(&[(MEMBER, "[package]\nname='x'"), ("Cargo.toml", ROOT)]),
            Ok(Some("2015".into()))
        );
        assert_eq!(
            run(&[(MEMBER, "[package]\nedition='2021'")]),
            Ok(Some("2021".into()))
        );
    }
    #[test]
    fn inherits_from_root_same_file_or_explicit_workspace() {
        for files in [
            vec![(MEMBER, INHERIT), ("Cargo.toml", ROOT)],
            vec![(
                MEMBER,
                "[package]\nedition.workspace=true\n[workspace.package]\nedition='2024'",
            )],
            vec![
                (
                    MEMBER,
                    "[package]\nedition.workspace=true\nworkspace='../shared'",
                ),
                ("shared/Cargo.toml", ROOT),
            ],
        ] {
            assert_eq!(run(&files), Ok(Some("2024".into())));
        }
    }
    #[test]
    fn rejects_invalid_inheritance_and_escaping_paths() {
        for content in [
            "[package",
            "[package]\nedition=2021",
            "[package]\nedition='--help'",
            INHERIT,
            "[package]\nedition.workspace=true\nworkspace='../..'",
            "[package]\nedition.workspace=true\nworkspace='C:/other'",
            "[package]\nedition.workspace=false",
        ] {
            assert!(run(&[(MEMBER, content)]).is_err(), "{content}");
        }
    }
}
