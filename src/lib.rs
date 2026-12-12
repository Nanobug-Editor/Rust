//! Rust language features for Nanobug, executed as a WASM plugin.

#![cfg(any(test, target_arch = "wasm32"))]

mod adapter;
mod completion;
mod project;

use nanobug_plugin_sdk::{
    DocumentSnapshot, Edit, Input, Output, PluginEvent, Service, ServiceRequest, export_plugin,
    language::{ProjectAncestors, SyntaxQuery},
};
use serde_json::Value;

/// Callback tokens distinguish the original purpose when the host returns a service result.
const PRESENT: u32 = 1;
const DIAGNOSE: u32 = 2;
const PROJECT: u32 = 3;
const FORMAT: u32 = 4;

export_plugin!(handle);

/// Dispatch a host `input` and produce a version-bound result or one service request.
pub fn handle(input: Input) -> Output {
    let document = input.document.as_ref().filter(|doc| is_rust(doc));
    match input.event {
        PluginEvent::Open | PluginEvent::DocumentChanged if document.is_some() => parse(PRESENT),
        PluginEvent::Diagnose if document.is_some() => parse(DIAGNOSE),
        PluginEvent::Format {
            selection: Some(_), ..
        } => format_error("Rustfmt formats whole files. Run :format in normal mode."),
        PluginEvent::Format {
            selection: None, ..
        } if input.document.is_some() => wait(FORMAT, Service::FormatLanguage {tool:"rustfmt".into()}),
        PluginEvent::Format { .. } => format_error("Open a Rust file to format it."),
        PluginEvent::Complete { offset } => Output {
            completion_items: document
                .map(|doc| completion::items(&doc.text, offset))
                .unwrap_or_default(),
            ..Output::default()
        },
        PluginEvent::Command { id, .. } if id == "rust-project" => wait(
            PROJECT,
            Service::ReadProjectAncestors {
                names: ["Cargo.toml", "rust-toolchain", "rust-toolchain.toml"]
                    .into_iter()
                    .map(str::to_owned)
                    .collect(),
            },
        ),
        PluginEvent::ServiceResult { result } if result.token == FORMAT => {
            format_result(input.document.as_ref(), result.value)
        }
        PluginEvent::ServiceResult { result } => {
            let value = match result.value {
                Ok(value) => value,
                Err(error) => {
                    return Output {
                        message: error,
                        ..Output::default()
                    };
                }
            };
            if result.token == PROJECT {
                return match serde_json::from_value::<ProjectAncestors>(value) {
                    Ok(data) => Output {
                        message: project::describe(data),
                        ..Output::default()
                    },
                    Err(error) => Output {
                        message: error.to_string(),
                        ..Output::default()
                    },
                };
            }
            let Some(doc) = document else {
                return Output::default();
            };
            let Ok(parsed) = serde_json::from_value::<SyntaxQuery>(value) else {
                return Output::default();
            };
            if (parsed.opening, parsed.revision) != (doc.opening, doc.revision) {
                return Output::default();
            }
            match result.token {
                PRESENT => Output {
                    document_features: Some(
                        nanobug_plugin_sdk::language::DocumentFeatures::from_captures(
                            &doc.text,
                            parsed.captures,
                        ),
                    ),
                    ..Output::default()
                },
                DIAGNOSE => Output {
                    message: if parsed.complete {
                        String::new()
                    } else {
                        "Rust syntax results reached the parsing limit.".into()
                    },
                    diagnostics: parsed.diagnostics,
                    ..Output::default()
                },
                _ => Output::default(),
            }
        }
        _ => Output::default(),
    }
}

/// Convert stdout for the original document snapshot into one whole-file edit when it changed.
fn format_result(document: Option<&DocumentSnapshot>, result: Result<Value, String>) -> Output {
    let formatted = match result {
        Ok(Value::String(formatted)) => formatted,
        Ok(_) => return format_error("Rustfmt returned an invalid response."),
        Err(error) => return format_error(error),
    };
    let Some(document) = document else {
        return format_error("The Rust document snapshot is unavailable.");
    };
    if document.text == formatted {
        return Output::default();
    }
    Output {
        edits: vec![Edit {
            start: 0,
            end: document.text.len(),
            text: formatted,
        }],
        ..Output::default()
    }
}

/// Report a failed format without proposing any edits to the document.
fn format_error(error: impl Into<String>) -> Output {
    Output {
        format_error: Some(error.into()),
        ..Output::default()
    }
}

/// Check `doc` across both Windows and Unix path spellings through its suffix.
fn is_rust(doc: &DocumentSnapshot) -> bool {
    doc.path
        .as_deref()
        .and_then(std::path::Path::extension)
        .and_then(std::ffi::OsStr::to_str)
        .is_some_and(|extension| extension.eq_ignore_ascii_case("rs"))
}

/// Request Rust captures and parser errors in the worker's shared tree cache.
fn parse(token: u32) -> Output {
    wait(
        token,
        Service::QuerySyntax {
            language: "rust".into(),
            query: if token == PRESENT {
                format!(
                    "{}{}",
                    nanobug_plugin_sdk::language::HIGHLIGHT_QUERY_PREFIX,
                    include_str!("../queries/rust.scm")
                )
            } else {
                include_str!("../queries/rust.scm").into()
            },
        },
    )
}

/// Keep the originating request open until `operation` returns under `token`.
fn wait(token: u32, operation: Service) -> Output {
    Output {
        services: vec![ServiceRequest { token, operation }],
        await_service: true,
        ..Output::default()
    }
}
