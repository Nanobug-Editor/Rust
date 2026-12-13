//! Rust-specific diagnostics run in the plugin's isolated language adapter.
use nanobug_plugin_sdk::language::adapter::DiagnosticResponse;
use nanobug_plugin_sdk::language::{ByteRange, SyntaxKind};
use serde_json::{Value, json};
use std::collections::BTreeSet;
nanobug_plugin_sdk::export_language_adapter!(adapt);

fn adapt(input: Value) -> Value {
    match input["hook"].as_str() {
        Some("formatter") => json!(crate::project::formatter::resolve(input)),
        Some("status") => json!(nanobug_plugin_sdk::profiles::ServerStatus {
            ready: input["params"]["quiescent"].as_bool(),
        }),
        Some("semantic") => semantic(&input).unwrap_or_default(),
        Some("diagnostic") => json!(entry(&input)),
        _ => Value::Null,
    }
}

/// Query the project model only when the unsaved syntax might be a renamed binary entry.
fn entry(input: &Value) -> Option<DiagnosticResponse> {
    let document = json!({"uri":input["uri"]});
    let state = &input["state"];
    let result = &input["result"];
    let range = match state["step"].as_str() {
        None => {
            if input["cache"] == false {
                return None;
            }
            let range = missing_entry_range(input)?;
            if input["cache"] != true {
                return Some(DiagnosticResponse::follow_up(
                    "experimental/parentModule",
                    json!({"textDocument":document,"position":{"line":0,"character":0}}),
                    json!({"step":"parent","range":range}),
                ));
            }
            range
        }
        Some("parent") => {
            let links = result.as_array()?;
            if !links.iter().any(|link| {
                link.get("targetUri")
                    .or_else(|| link.get("uri"))
                    .and_then(Value::as_str)
                    .is_some_and(|uri| {
                        uri.split(['?', '#'])
                            .next()
                            .and_then(|s| s.rsplit('/').next())
                            == Some("Cargo.toml")
                    })
            }) {
                return Some(DiagnosticResponse {
                    item: Some(Value::Null),
                    cache: (!links.is_empty()).then_some(Value::Bool(false)),
                    ..Default::default()
                });
            }
            state["range"].clone()
        }
        Some("binary") => {
            let runnables = result.as_array()?;
            let runs = || {
                runnables
                    .iter()
                    .filter(|r| r["args"]["cargoArgs"][0] == "run")
            };
            let binary = runs().any(|r| r["location"].is_null());
            let entry = runs().any(|r| !r["location"].is_null());
            let mut reply = DiagnosticResponse {
                item: Some(Value::Null),
                ..Default::default()
            };
            if binary
                || runnables.iter().any(|r| {
                    r["args"]["cargoArgs"][0] == "check" && r["args"]["cargoArgs"][1] == "--package"
                })
            {
                reply.cache = Some(binary.into());
            }
            if binary && !entry {
                reply.item = Some(
                    json!({"range":state["range"],"severity":1,"code":"E0601","source":"nanobug","message":"`main` function not found in this binary crate"}),
                );
            }
            return Some(reply);
        }
        _ => return None,
    };
    Some(DiagnosticResponse::follow_up(
        "experimental/runnables",
        json!({"textDocument":document}),
        json!({"step":"binary","range":range}),
    ))
}

fn missing_entry_range(input: &Value) -> Option<Value> {
    let edited = input["text"].as_str()?;
    let saved = input["saved"].as_str();
    if saved == Some(edited) {
        return None;
    }
    let new = root_functions(edited, &input["text_nodes"])?;
    if new.iter().any(|(name, _)| *name == "main") {
        return None;
    }
    let renamed = saved.filter(|s| s.contains("main")).and_then(|text| {
        let old: BTreeSet<_> = root_functions(text, &input["saved_nodes"])?
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        if !old.contains("main") {
            return None;
        }
        let mut added = new.iter().filter(|(name, _)| !old.contains(name));
        let (_, range) = added.next()?;
        added.next().is_none().then(|| range.clone())
    });
    let end = edited.trim_end().len();
    let range = renamed.unwrap_or(end..end);
    Some(json!({"start":position_at(edited,range.start)?,"end":position_at(edited,range.end)?}))
}

fn root_functions<'a>(
    text: &'a str,
    nodes: &Value,
) -> Option<Vec<(&'a str, std::ops::Range<usize>)>> {
    let mut functions = Vec::new();
    for node in nodes.as_array()? {
        let source = text.get(node[1].as_u64()? as usize..node[2].as_u64()? as usize)?;
        match node[0].as_str()? {
            "inner_attribute_item" if source.contains("no_main") => return None,
            "macro_invocation" | "expression_statement" => return None,
            "use_declaration"
                if source
                    .split(|c: char| !c.is_alphanumeric() && c != '_')
                    .any(|s| s == "main")
                    || source.contains('*') =>
            {
                return None;
            }
            "function_item" => {
                let range = node[3][0].as_u64()? as usize..node[3][1].as_u64()? as usize;
                let name = text.get(range.clone())?;
                functions.push((name.strip_prefix("r#").unwrap_or(name), range));
            }
            _ => {}
        }
    }
    Some(functions)
}

fn position_at(text: &str, offset: usize) -> Option<Value> {
    let prefix = text.get(..offset)?;
    let line = prefix
        .as_bytes()
        .iter()
        .filter(|&&byte| byte == b'\n')
        .count();
    let column = prefix.rsplit('\n').next()?.encode_utf16().count();
    Some(json!({"line": line, "character": column}))
}

#[derive(Default)]
struct ModulePath {
    module: Option<ByteRange>,
    consumed: usize,
    separator: bool,
}

impl ModulePath {
    /// Consume one semantic token and return its module qualifier when the path is complete.
    fn qualifier<'a>(
        &mut self,
        text: &'a str,
        range: ByteRange,
        kind: Option<SyntaxKind>,
    ) -> Option<&'a str> {
        if kind == Some(SyntaxKind::Module) {
            self.module = Some(range);
            self.consumed = range.end;
            self.separator = false;
            return None;
        }
        let module = self.module.take()?;
        // Depending on the server's highlighting settings, the separator may be an uncolored gap.
        match text.get(self.consumed..range.start)?.trim() {
            "" => {}
            "::" if !self.separator => self.separator = true,
            _ => return None,
        }
        if kind != Some(SyntaxKind::Comment) {
            if self.separator || &text[range.start..range.end] != "::" {
                return self.separator.then(|| &text[module.start..module.end]);
            }
            self.separator = true;
        }
        self.module = Some(module);
        self.consumed = range.end;
        None
    }
}

fn semantic(input: &Value) -> Option<Value> {
    let data = input["data"].as_array()?;
    let text = input["text"].as_str()?;
    let types = input["legend"]["tokenTypes"].as_array()?;
    let unresolved = types.iter().position(|s| s == "unresolvedReference");
    let kinds: Vec<_> = types
        .iter()
        .map(|kind| match kind.as_str()? {
            "namespace" => Some(SyntaxKind::Module),
            "comment" => Some(SyntaxKind::Comment),
            _ => None,
        })
        .collect();
    let excluded = input["legend"]["tokenModifiers"]
        .as_array()
        .into_iter()
        .flatten()
        .take(32)
        .enumerate()
        .filter(|(_, s)| {
            matches!(
                s.as_str(),
                Some("documentation" | "injected" | "attribute" | "macro" | "procMacro")
            )
        })
        .fold(0usize, |mask, (n, _)| mask | (1 << n));
    if !data.len().is_multiple_of(5) {
        return None;
    }
    let mut lines = text.split_inclusive('\n');
    let mut base = 0usize;
    let mut line = lines.next().unwrap_or("");
    let (mut column, mut cursor_column, mut cursor) = (0usize, 0usize, 0usize);
    let mut members = Vec::new();
    let mut line_number = 0usize;
    let mut module_path = ModulePath::default();
    for token in data.chunks_exact(5) {
        // Keep painting bounded while checking module references throughout a large file.
        if members.len() >= 200 {
            break;
        }
        let unsigned = |i: usize| usize::try_from(token[i].as_u64()?).ok();
        let delta = unsigned(0)?;
        line_number = line_number.checked_add(delta)?;
        for _ in 0..delta {
            base = base.checked_add(line.len())?;
            line = lines.next()?;
        }
        if delta > 0 {
            column = 0;
            cursor = 0;
            cursor_column = 0
        }
        column = column.checked_add(unsigned(1)?)?;
        let end = column.checked_add(unsigned(2)?)?;
        let line_text = line.trim_end_matches(['\r', '\n']);
        let mut advance = |target| {
            if target < cursor_column {
                return None;
            }
            for ch in line_text[cursor..].chars() {
                if cursor_column >= target {
                    break;
                }
                cursor_column += ch.len_utf16();
                cursor += ch.len_utf8();
            }
            (cursor_column == target).then_some(base + cursor)
        };
        let start = advance(column)?;
        let finish = advance(end)?;
        let index = unsigned(3)?;
        let kind = kinds.get(index).copied().flatten();
        let range = ByteRange { start, end: finish };
        let bits = unsigned(4)?;
        if let Some(module) = module_path.qualifier(text, range, kind)
            && Some(index) == unresolved
            && bits & excluded == 0
            && start < finish
        {
            let name = &text[start..finish];
            members.push(json!({
                    "range": {"start": {"line": line_number, "character": column}, "end": {"line": line_number, "character": end}},
                    "severity": 1, "source": "nanobug", "code": "unresolved-module-member",
                    "message": format!("Cannot find `{name:.200}` in module `{module:.200}`"),
                }));
        }
    }
    Some(Value::Array(members))
}

#[test]
fn diagnostic_continuation_preserves_range_and_can_clear_a_previous_item() {
    let range = json!({"start":{"line":2,"character":4},"end":{"line":2,"character":7}});
    let next = adapt(
        json!({"hook":"diagnostic","state":{"step":"parent","range":range},
        "result":[{"targetUri":"file:///workspace/Cargo.toml"}]}),
    );
    assert_eq!(next["method"], "experimental/runnables");
    assert_eq!(next["state"]["range"], range);
    let binary = |result| adapt(json!({"hook":"diagnostic","state":next["state"],"result":result}));
    let error = binary(json!([{"args":{"cargoArgs":["run"]}}]));
    assert_eq!(error["item"]["range"], range);
    assert_eq!(error["cache"], true);
    assert_eq!(binary(json!([])), json!({"item":null}));
    assert!(adapt(json!({"hook":"diagnostic","cache":false})).is_null());
}

#[test]
fn analyzer_reports_readiness_and_ignores_unknown_status() {
    assert_eq!(
        adapt(json!({"hook":"status","params":{"quiescent":true}})),
        json!({"ready":true})
    );
    assert_eq!(
        adapt(json!({"hook":"status","params":{"other":false}})),
        json!({"ready":null})
    );
}
