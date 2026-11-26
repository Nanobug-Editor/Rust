//! Rust keyword and template completions using the editor's UTF-8 replacement ranges.

use nanobug_plugin_sdk::{Edit, language::Completion};
use unicode_ident::is_xid_continue;

/// Stable Rust keywords, including contextual keywords useful in declarations.
const KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "false", "fn", "for", "gen", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut",
    "pub", "ref", "return", "self", "Self", "static", "struct", "super", "trait", "true", "type",
    "union", "unsafe", "use", "where", "while", "yield",
];

/// Templates matched by their trigger, with indentation added by the provider.
const TEMPLATES: &[(&str, &str, &str)] = &[
    ("fn", "fn · function", "fn name() {\n    todo!()\n}"),
    (
        "match",
        "match · expression",
        "match value {\n    _ => todo!(),\n}",
    ),
    (
        "test",
        "#[test] · unit test",
        "#[test]\nfn test_name() {\n    todo!()\n}",
    ),
    (
        "struct",
        "struct · declaration",
        "struct Name {\n    field: Type,\n}",
    ),
    ("impl", "impl · implementation", "impl Type {\n}\n"),
];

/// Match the identifier around `offset` in `text` and replace it as one edit.
pub(super) fn items(text: &str, offset: usize) -> Vec<Completion> {
    let Some(before) = text.get(..offset) else {
        return Vec::new();
    };
    let after = &text[offset..];
    let line = before.rsplit('\n').next().unwrap_or_default();
    let start = offset
        - line
            .char_indices()
            .rev()
            .take_while(|&(_, ch)| is_xid_continue(ch))
            .map(|(_, ch)| ch.len_utf8())
            .sum::<usize>();
    if text[..start].ends_with("r#") {
        return Vec::new();
    }
    let end = offset
        + after
            .chars()
            .take_while(|&ch| is_xid_continue(ch))
            .map(char::len_utf8)
            .sum::<usize>();
    let prefix = &text[start..offset];
    let line_prefix = &line[..line.len() - prefix.len()];
    let indent: String = line_prefix
        .chars()
        .take_while(|ch| matches!(ch, ' ' | '\t'))
        .collect();
    let line_end = after.split('\n').next().unwrap_or_default();
    let line_has_only_trigger = indent.len() == line_prefix.len()
        && line_end
            .get(end - offset..)
            .is_some_and(|tail| tail.trim().is_empty());
    let item = |label: &str, text: String| Completion {
        label: label.into(),
        edit: Edit { start, end, text },
    };

    let mut candidates = Vec::new();
    if line_has_only_trigger {
        for &(trigger, label, body) in TEMPLATES {
            if trigger.starts_with(prefix) {
                let body = body.replace('\n', &format!("\n{indent}"));
                candidates.push(item(label, body));
            }
        }
    }
    for &word in KEYWORDS {
        if word.starts_with(prefix) && word != &text[start..end] {
            candidates.push(item(word, word.into()));
        }
    }
    candidates
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replacement_includes_unfinished_identifier_suffix_and_keeps_indent() {
        let text = "\ttest_placeholder\n";
        let items = items(text, 5);
        let test = items
            .iter()
            .find(|item| item.label.starts_with("#[test]"))
            .unwrap();
        assert_eq!(&text[test.edit.start..test.edit.end], "test_placeholder");
        assert_eq!(
            test.edit.text,
            "#[test]\n\tfn test_name() {\n\t    todo!()\n\t}"
        );
        assert!(items.iter().all(|item| item.edit.start == 1));
    }

    #[test]
    fn raw_and_unicode_identifiers_do_not_turn_into_keywords() {
        assert!(items("r#fn", 4).is_empty());
        assert!(items("éfn", 4).is_empty());
        assert!(items("éfn", 1).is_empty());
    }
}
