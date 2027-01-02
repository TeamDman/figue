use super::{CliHelpArgument, CliHelpConfigRoot};
use crate::output::terminal_safe;
use owo_colors::OwoColorize;
use unicode_width::UnicodeWidthStr;
pub(super) fn command_display(program: &str, path: &[String]) -> String {
    if path.is_empty() {
        terminal_safe(program)
    } else {
        terminal_safe(&format!("{program} {}", path.join(" ")))
    }
}

pub(super) fn style_heading(value: &str, color: bool) -> String {
    let safe = terminal_safe(value);
    if color {
        safe.yellow().bold().to_string()
    } else {
        safe
    }
}
pub(super) fn style_name(value: &str, color: bool) -> String {
    let safe = terminal_safe(value);
    if color {
        safe.green().to_string()
    } else {
        safe
    }
}
pub(super) fn write_config_roots(
    out: &mut String,
    roots: &[CliHelpConfigRoot],
    width: usize,
    color: bool,
) {
    use std::fmt::Write as _;
    for root in roots {
        let _ = writeln!(
            out,
            "  {} <FILE>  {}",
            style_name(&root.flag, color),
            terminal_safe(
                root.summary
                    .as_deref()
                    .unwrap_or("Load configuration values from a file.")
            )
        );
        let files = root
            .file_extensions
            .iter()
            .map(|ext| format!(".{}", ext.trim_start_matches('.')))
            .collect::<Vec<_>>()
            .join(", ");
        let _ = writeln!(out, "    Supported file formats: {files}.");
        write_arguments(out, &root.overrides, width, color);
    }
}

pub(super) fn write_arguments(
    out: &mut String,
    args: &[CliHelpArgument],
    width: usize,
    color: bool,
) {
    use std::fmt::Write as _;
    let rows = args
        .iter()
        .map(|arg| {
            let mut label = arg.spellings.join(", ");
            if !arg.positional
                && let Some(value) = &arg.value_label
            {
                if arg.optional_value {
                    let _ = write!(label, "[=<{value}>]");
                } else {
                    let _ = write!(label, " <{value}>");
                }
            }
            let mut desc = arg.summary.clone().unwrap_or_default();
            if let Some(default) = &arg.default_value {
                let _ = write!(desc, " [default: {default}]");
            } else if arg.required {
                desc.push_str(" [required]");
            }
            if arg.multiple {
                desc.push_str(" [repeatable]");
            }
            if !arg.enum_values.is_empty() {
                let _ = write!(desc, " [values: {}]", arg.enum_values.join(", "));
            }
            (terminal_safe(&label), terminal_safe(desc.trim()))
        })
        .collect::<Vec<_>>();
    let label_width = rows
        .iter()
        .map(|(label, _)| label.width())
        .max()
        .unwrap_or(0);
    let label_width = if width == 0 {
        label_width
    } else {
        label_width.min(width / 2)
    };
    for (label, desc) in rows {
        let _ = write!(out, "  {}", style_name(&label, color));
        if !desc.is_empty() {
            let used = label.width();
            let indent = label_width + 4;
            if used > label_width {
                let _ = write!(out, "\n{}", " ".repeat(indent));
            } else {
                out.push_str(&" ".repeat(label_width - used + 2));
            }
            let line_width = if width == 0 {
                usize::MAX
            } else {
                width.saturating_sub(indent).max(15)
            };
            let mut count: usize = 0;
            for word in desc.split_whitespace() {
                let word_width = word.width();
                if count > 0 {
                    if count.saturating_add(1).saturating_add(word_width) > line_width {
                        let _ = write!(out, "\n{}", " ".repeat(indent));
                        count = 0;
                    } else {
                        out.push(' ');
                        count += 1;
                    }
                }
                out.push_str(word);
                count += word_width;
            }
        }
        out.push('\n');
    }
}
