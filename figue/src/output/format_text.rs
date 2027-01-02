use super::literal_ranges::literal_ranges;
use facet_pretty::{ColorMode, PrettyPrinter};
use facet_reflect::Peek;
use owo_colors::OwoColorize;

pub(super) fn pretty_peek(value: Peek<'_, '_>) -> String {
    PrettyPrinter::new()
        .with_colors(ColorMode::Never)
        .format_peek(value)
}

/// Escape terminal controls in data before adding application styles.
pub(crate) fn terminal_safe(text: &str) -> String {
    let mut safe = String::new();
    for ch in text.chars() {
        if ch.is_control() && !matches!(ch, '\n' | '\t') {
            safe.extend(ch.escape_default());
        } else {
            safe.push(ch);
        }
    }
    safe
}

pub(super) fn render_terminal(value: Peek<'_, '_>, color: bool) -> String {
    let plain = pretty_peek(value);
    if !color {
        return terminal_safe(&plain);
    }
    // Normal output keeps the Facet printer's complete, syntax-highlighted
    // presentation. If the unstyled value itself contains terminal controls,
    // never blindly trust an ANSI stream containing those same controls.
    if !plain
        .chars()
        .any(|ch| ch.is_control() && !matches!(ch, '\n' | '\t'))
    {
        return PrettyPrinter::new()
            .with_colors(ColorMode::Always)
            .format_peek(value);
    }
    // In the exceptional control-data case, differentiate literal and layout
    // styling after escaping data. This uses the *redaction-aware* printer's
    // output rather than the separate span printer (which may expose secrets).
    let mut out = String::new();
    for (segment, literal) in protected_segments(&plain) {
        let safe = terminal_safe(segment);
        if literal {
            out.push_str(&safe.green().to_string());
        } else {
            out.push_str(&safe.cyan().to_string());
        }
    }
    out
}

fn protected_segments(text: &str) -> Vec<(&str, bool)> {
    let ranges = literal_ranges(text);
    let mut cursor = 0;
    let mut segments = Vec::new();
    for range in ranges {
        if cursor < range.start {
            segments.push((&text[cursor..range.start], false));
        }
        segments.push((&text[range.clone()], true));
        cursor = range.end;
    }
    if cursor < text.len() {
        segments.push((&text[cursor..], false));
    }
    segments
}

/// Collapse layout whitespace, not any plausible quoted literal content.
/// Ambiguous regular strings are conservatively left intact rather than guessing
/// whether a backslash was emitted by a Debug formatter or by Facet's display.
pub(super) fn compact_facet(text: &str) -> String {
    let mut out = String::new();
    let mut space = false;
    for (segment, literal) in protected_segments(text) {
        if literal {
            if space && !out.is_empty() {
                out.push(' ');
            }
            out.push_str(segment);
            space = false;
        } else {
            for ch in segment.chars() {
                if ch.is_whitespace() {
                    space = true;
                } else {
                    if space && !out.is_empty() {
                        out.push(' ');
                    }
                    out.push(ch);
                    space = false;
                }
            }
        }
    }
    out
}

/// Indent only structural newlines of a nested reflection display.
pub(super) fn indent_facet(text: &str) -> String {
    let mut out = String::new();
    for (segment, literal) in protected_segments(text) {
        if literal {
            out.push_str(segment);
        } else {
            out.push_str(&segment.replace('\n', "\n  "));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compaction_preserves_escaped_and_raw_literals() {
        let raw = r##"Outer {
            value: r"two  spaces",
            other: r#"more  spaces"#,
        }"##;
        assert!(compact_facet(raw).contains(r#"r"two  spaces""#));
        assert!(compact_facet(raw).contains(r##"r#"more  spaces"#"##));
        let escaped = r#"Outer { value: "hello \"two  spaces\"", other: "a  b" }"#;
        assert!(compact_facet(escaped).contains(r#""hello \"two  spaces\"""#));
        let multiline = "Outer {\n  x: r\"a\n b\",\n}";
        assert_eq!(indent_facet(multiline), "Outer {\n    x: r\"a\n b\",\n  }");
    }
}
