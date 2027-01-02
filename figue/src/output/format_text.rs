use super::native_spans::{NativeStyle, native_spans};
use facet_pretty::{ColorMode, PrettyPrinter};
use facet_reflect::Peek;
use std::ops::Range;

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
    let Some(spans) = native_spans(value, &plain) else {
        // Never emit the unverified ANSI stream or guess about string/control
        // boundaries. This includes native dynamic strings whose coloured
        // Display differs from their uncoloured Debug representation.
        return terminal_safe(&plain);
    };
    let mut out = String::new();
    for (range, style) in spans {
        out.push_str(&style.render(&terminal_safe(&plain[range])));
    }
    out
}

fn compact_layout(text: &str, spans: &[(Range<usize>, NativeStyle)]) -> String {
    let mut out = String::new();
    let mut space = false;
    for (range, style) in spans {
        let segment = &text[range.clone()];
        if style.protects_content(segment) {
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

/// Collapse layout whitespace only where the native printer's marker pass
/// verified the exact text and spans. Preserve the plain presentation on a
/// mismatch, rather than changing potentially literal bytes.
pub(super) fn compact_facet(value: Peek<'_, '_>) -> String {
    let plain = pretty_peek(value);
    match native_spans(value, &plain) {
        Some(spans) => compact_layout(&plain, &spans),
        None => plain,
    }
}

/// Indent only structural newlines of a nested reflection display.
pub(super) fn indent_facet(value: Peek<'_, '_>) -> String {
    let plain = pretty_peek(value);
    let Some(spans) = native_spans(value, &plain) else {
        return plain;
    };
    let mut out = String::new();
    for (range, style) in spans {
        let segment = &plain[range];
        if style.protects_content(segment) {
            out.push_str(segment);
        } else {
            out.push_str(&segment.replace('\n', "\n  "));
        }
    }
    out
}
