use super::presentation::{
    command_display, style_heading, style_name, write_arguments, write_config_roots,
};
use super::{CliHelpArgument, CliHelpCommand, CliHelpConfigRoot, CliHelpMode};
use crate::output::terminal_safe;
use facet::Facet;
/// Typed help output shared by CLI, GUI and static manifest consumers.
#[derive(Debug, Clone, PartialEq, Eq, Facet)]
pub struct CliHelpOutput {
    /// Display name of executable.
    pub program_name: String,
    /// Version display supplied by host.
    pub version: Option<String>,
    /// Canonical requested command path.
    pub target: Vec<String>,
    /// Help presentation intent.
    pub mode: CliHelpMode,
    /// Overall application or target documentation.
    pub description: Option<String>,
    /// Arguments whose same declaration and spellings are visible at every
    /// listed invocation. Positionals are never hoisted.
    pub global_args: Vec<CliHelpArgument>,
    /// Command rows; in command mode the first row is the current target,
    /// followed by its immediate command children.
    pub commands: Vec<CliHelpCommand>,
    /// Configuration roots and override paths, listed once.
    pub config_roots: Vec<CliHelpConfigRoot>,
    /// Requested render width (0 means no wrapping).
    pub width: usize,
}

impl CliHelpOutput {
    /// Render compact terminal help with explicit color policy. Width is
    /// measured before styling; long names wrap rather than truncating.
    pub fn render(&self, color: bool) -> String {
        use std::fmt::Write as _;
        if self.mode == CliHelpMode::Short {
            return self
                .commands
                .iter()
                .filter(|command| command.invokable)
                .map(|command| command_display(&self.program_name, &command.path))
                .collect::<Vec<_>>()
                .join("\n");
        }
        if self.mode == CliHelpMode::Command {
            return self.render_command(color);
        }
        let mut out = String::new();
        let title = command_display(&self.program_name, &self.target);
        let _ = write!(out, "{}", style_heading(&title, color));
        if let Some(version) = &self.version {
            let _ = write!(out, " {}", terminal_safe(version));
        }
        out.push('\n');
        if let Some(description) = &self.description {
            let _ = writeln!(out, "{}", terminal_safe(description));
        }
        if !self.global_args.is_empty() {
            let _ = writeln!(out, "\n{}:", style_heading("GLOBAL OPTIONS", color));
            write_arguments(&mut out, &self.global_args, self.width, color);
        }
        if !self.config_roots.is_empty() {
            let _ = writeln!(out, "\n{}:", style_heading("CONFIGURATION", color));
            write_config_roots(&mut out, &self.config_roots, self.width, color);
        }
        let _ = writeln!(out, "\n{}:", style_heading("COMMANDS", color));
        for command in &self.commands {
            let display = command_display(&self.program_name, &command.path);
            let _ = write!(out, "{}", style_name(&display, color));
            if let Some(summary) = &command.summary {
                let _ = write!(out, "  {}", terminal_safe(summary));
            }
            out.push('\n');
            if !command.aliases.is_empty() {
                let _ = writeln!(
                    out,
                    "  aliases: {}",
                    terminal_safe(&command.aliases.join(", "))
                );
            }
            if !command.invokable {
                out.push_str("  <COMMAND>\n");
            }
            write_arguments(&mut out, &command.arguments, self.width, color);
            if let Some(details) = &command.details {
                let _ = writeln!(out, "  {}", terminal_safe(details));
            }
            if let Some(source) = &command.implementation_source {
                let _ = writeln!(out, "  Implementation: {}", terminal_safe(source));
            }
            if let Some(url) = &command.implementation_url {
                let _ = writeln!(out, "  {}", terminal_safe(url));
            }
        }
        out.trim_end().to_owned()
    }

    fn render_command(&self, color: bool) -> String {
        use std::fmt::Write as _;
        let mut out = String::new();
        let title = command_display(&self.program_name, &self.target);
        let _ = write!(out, "{}", style_heading(&title, color));
        if let Some(version) = &self.version {
            let _ = write!(out, " {}", terminal_safe(version));
        }
        out.push('\n');
        if let Some(description) = &self.description {
            let _ = writeln!(out, "{}", terminal_safe(description));
        }
        let Some((current, children)) = self.commands.split_first() else {
            return out.trim_end().to_owned();
        };
        let options = current
            .arguments
            .iter()
            .filter(|argument| !argument.positional)
            .chain(&self.global_args)
            .cloned()
            .collect::<Vec<_>>();
        let positionals = current
            .arguments
            .iter()
            .filter(|argument| argument.positional)
            .cloned()
            .collect::<Vec<_>>();
        let _ = write!(out, "\n{}:\n    {title}", style_heading("USAGE", color));
        if !options.is_empty() || !self.config_roots.is_empty() {
            out.push_str(" [OPTIONS]");
        }
        for argument in &positionals {
            let label = argument
                .spellings
                .first()
                .map(String::as_str)
                .unwrap_or("<VALUE>");
            if argument.required {
                let _ = write!(out, " {}", terminal_safe(label));
            } else {
                let _ = write!(out, " [{}]", terminal_safe(label.trim_matches(['<', '>'])));
            }
            if argument.multiple {
                out.push_str("...");
            }
        }
        if !children.is_empty() {
            out.push_str(if current.invokable {
                " [COMMAND]"
            } else {
                " <COMMAND>"
            });
        }
        out.push('\n');
        if !positionals.is_empty() {
            let _ = writeln!(out, "\n{}:", style_heading("ARGUMENTS", color));
            write_arguments(&mut out, &positionals, self.width, color);
        }
        if !options.is_empty() || !self.config_roots.is_empty() {
            let _ = writeln!(out, "\n{}:", style_heading("OPTIONS", color));
            write_arguments(&mut out, &options, self.width, color);
            write_config_roots(&mut out, &self.config_roots, self.width, color);
        }
        if !children.is_empty() {
            let _ = writeln!(out, "\n{}:", style_heading("COMMANDS", color));
            for child in children {
                let name = child.path.last().map(String::as_str).unwrap_or("");
                let _ = write!(out, "    {}", style_name(name, color));
                if !child.aliases.is_empty() {
                    let _ = write!(
                        out,
                        "  [aliases: {}]",
                        terminal_safe(&child.aliases.join(", "))
                    );
                }
                if let Some(summary) = &child.summary {
                    let _ = write!(out, "  {}", terminal_safe(summary));
                }
                out.push('\n');
            }
        }
        if let Some(details) = &current.details {
            let _ = writeln!(out, "\n{}", terminal_safe(details));
        }
        if let Some(source) = &current.implementation_source {
            let _ = writeln!(out, "\nImplementation: {}", terminal_safe(source));
        }
        if let Some(url) = &current.implementation_url {
            let _ = writeln!(out, "{}", terminal_safe(url));
        }
        out.trim_end().to_owned()
    }
}
