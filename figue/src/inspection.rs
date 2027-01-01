//! Semantic, inspectable command outcomes independent of terminal presentation.
use crate::output::terminal_safe;
use crate::{
    DescribedShapeType, DriverOutput, OutputContext, OutputFormatError, OutputFormatRegistry,
    OutputShape,
};
use facet::Facet;
use owo_colors::OwoColorize;
use unicode_width::UnicodeWidthStr;

/// A parsed command or a side-effect-free inspection result.
pub enum ParseOutcome<T> {
    /// Fully validated invocation and its standard driver report.
    Invoke(DriverOutput<T>),
    /// A built-in inspection that does not require a complete invocation.
    Inspect(Inspection),
}

/// A semantic built-in inspection result and its explicitly selected format.
pub struct Inspection {
    /// Individual built-in result; serialized directly, without an extra enum wrapper.
    pub output: InspectionOutput,
    /// Requested global output-format ID, if supplied in the application's schema.
    pub requested_format: Option<String>,
}

/// Semantic inspection dispatch. Each branch has a distinct output shape.
pub enum InspectionOutput {
    /// Command help, recursive catalogue, or short command paths.
    Help(CliHelpOutput),
    /// Program version information.
    Version(CliVersionOutput),
    /// Publicly registered shape catalogue.
    ShapeList(CliShapeListOutput),
    /// Description of a particular shape or command output.
    ShapeShow(CliShapeShowOutput),
}

impl Inspection {
    /// Render an inspection through the same output-format registry as normal
    /// command results. Hosts may instead match on `output` to present it.
    pub fn render(
        &self,
        registry: &OutputFormatRegistry,
        context: OutputContext,
    ) -> Result<String, OutputFormatError> {
        let format = self.requested_format.as_deref().unwrap_or("auto");
        match &self.output {
            InspectionOutput::Help(value) => registry.render(
                format,
                value,
                context,
                Some(&|value, color| value.render(color)),
            ),
            InspectionOutput::Version(value) => {
                registry.render(format, value, context, Some(&|value, _| value.render()))
            }
            InspectionOutput::ShapeList(value) => registry.render(
                format,
                value,
                context,
                Some(&|value, color| value.render(color)),
            ),
            InspectionOutput::ShapeShow(value) => registry.render(
                format,
                value,
                context,
                Some(&|value, color| value.render(color)),
            ),
        }
    }
}

/// Mode describing the requested help. Short remains a list of command paths.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Facet)]
#[repr(u8)]
#[facet(rename_all = "kebab-case")]
pub enum CliHelpMode {
    /// Help for one command or command group.
    Command,
    /// Recursive command catalogue containing each invokable command.
    List,
    /// Recursive command paths only.
    Short,
}

/// A typed help argument with effective spellings at this command level.
#[derive(Debug, Clone, PartialEq, Eq, Facet)]
pub struct CliHelpArgument {
    /// Effective option spellings, including aliases and short forms.
    pub spellings: Vec<String>,
    /// Facet argument's wire type identifier.
    pub value_type: String,
    /// Human-facing placeholder when a value is accepted.
    pub value_label: Option<String>,
    /// True if the option takes an optional rather than required value.
    pub optional_value: bool,
    /// True for positional operands.
    pub positional: bool,
    /// True if a value is required for successful invocation.
    pub required: bool,
    /// True for repeated values or counted flags.
    pub multiple: bool,
    /// Default shown to the user, when declared.
    pub default_value: Option<String>,
    /// Enumerated accepted values, if applicable.
    pub enum_values: Vec<String>,
    /// First doc paragraph.
    pub summary: Option<String>,
    /// Subsequent documentation.
    pub details: Option<String>,
}

/// One command in the help catalogue.
#[derive(Debug, Clone, PartialEq, Eq, Facet)]
pub struct CliHelpCommand {
    /// Command path relative to program, using canonical spellings.
    pub path: Vec<String>,
    /// Alternate spelling of the final segment.
    pub aliases: Vec<String>,
    /// True if this node accepts invocation without selecting a child.
    pub invokable: bool,
    /// Short description.
    pub summary: Option<String>,
    /// Additional documentation.
    pub details: Option<String>,
    /// Options and operands (shared global arguments are hoisted).
    pub arguments: Vec<CliHelpArgument>,
    /// Exact implementation location when enabled by the host.
    pub implementation_source: Option<String>,
    /// Optional implementation URL supplied by the host.
    pub implementation_url: Option<String>,
}

/// A configuration file root, with its logical command-line override surface.
#[derive(Debug, Clone, PartialEq, Eq, Facet)]
pub struct CliHelpConfigRoot {
    /// Config file flag.
    pub flag: String,
    /// Root documentation.
    pub summary: Option<String>,
    /// Supported file extensions.
    pub file_extensions: Vec<String>,
    /// Dotted CLI override paths.
    pub overrides: Vec<CliHelpArgument>,
}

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
            for root in &self.config_roots {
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
                write_arguments(&mut out, &root.overrides, self.width, color);
            }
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
}

fn command_display(program: &str, path: &[String]) -> String {
    if path.is_empty() {
        terminal_safe(program)
    } else {
        terminal_safe(&format!("{program} {}", path.join(" ")))
    }
}

fn style_heading(value: &str, color: bool) -> String {
    let safe = terminal_safe(value);
    if color {
        safe.yellow().bold().to_string()
    } else {
        safe
    }
}
fn style_name(value: &str, color: bool) -> String {
    let safe = terminal_safe(value);
    if color {
        safe.green().to_string()
    } else {
        safe
    }
}
fn write_arguments(out: &mut String, args: &[CliHelpArgument], width: usize, color: bool) {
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
            if arg.positional && !arg.enum_values.is_empty() {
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

/// Known source checkout state captured at build time (not runtime).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Facet)]
#[repr(u8)]
#[facet(rename_all = "kebab-case")]
pub enum CliWorktreeState {
    /// Build source matched a clean checkout.
    Clean,
    /// Build included local changes.
    Dirty,
    /// State was not recorded or could not be determined.
    Unknown,
}

/// Optional typed build metadata supplied by the application. Missing fields
/// are not invented by Figue; source identity should describe the actual build.
#[derive(Debug, Clone, Default, PartialEq, Eq, Facet)]
pub struct CliBuildMetadata {
    /// Semantic package version.
    pub semver: Option<String>,
    /// Repository URL (without credentials).
    pub git_url: Option<String>,
    /// Full Git object ID.
    pub git_revision: Option<String>,
    /// Branch name if the source was on a named branch.
    pub git_branch: Option<String>,
    /// Checkout state at build time.
    pub worktree_state: Option<CliWorktreeState>,
    /// Build timestamp (RFC 3339).
    pub built_at: Option<String>,
}

/// Structured version result. Version text is preserved verbatim so Figue
/// needn't guess build metadata out of consumer-specific version strings.
#[derive(Debug, Clone, PartialEq, Eq, Facet)]
pub struct CliVersionOutput {
    /// Display name as supplied by the application.
    pub program_name: String,
    /// Version and optional consumer-supplied build metadata.
    pub version: String,
    /// Absolute current executable path, when available.
    pub executable_path: Option<String>,
    /// Structured build provenance, when provided by the consumer.
    pub build_metadata: Option<CliBuildMetadata>,
}
impl CliVersionOutput {
    /// Legacy terminal version display.
    pub fn render(&self) -> String {
        terminal_safe(&format!("{} {}", self.program_name, self.version))
    }
}

/// One entry in the public shape catalogue.
#[derive(Debug, Clone, PartialEq, Eq, Facet)]
pub struct CliShapeListEntry {
    /// Display name.
    pub name: String,
    /// Canonical identity.
    pub shape: OutputShape,
    /// Structural kind (struct, enum, etc).
    pub kind: String,
    /// Short description.
    pub summary: Option<String>,
}

/// Shape list output.
#[derive(Debug, Clone, PartialEq, Eq, Facet)]
pub struct CliShapeListOutput {
    /// Name of executable.
    pub program_name: String,
    /// Filter used, if any.
    pub filter: Option<String>,
    /// Matching public shapes.
    pub entries: Vec<CliShapeListEntry>,
}
impl CliShapeListOutput {
    /// Deterministic terminal rendering.
    pub fn render(&self, color: bool) -> String {
        if self.entries.is_empty() {
            return match &self.filter {
                Some(filter) => format!(
                    "No shapes matching '{}' for {}.",
                    terminal_safe(filter),
                    terminal_safe(&self.program_name)
                ),
                None => format!(
                    "No shapes registered for {}.",
                    terminal_safe(&self.program_name)
                ),
            };
        }
        self.entries
            .iter()
            .map(|entry| {
                let mut line = format!(
                    "{} ({}) [{}]",
                    style_name(&entry.name, color),
                    terminal_safe(&entry.kind),
                    terminal_safe(&entry.shape.name)
                );
                if let Some(summary) = &entry.summary {
                    line.push_str(" — ");
                    line.push_str(&terminal_safe(summary));
                }
                line
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// Shape show / per-command output-shape inspection.
#[derive(Debug, Clone, PartialEq, Eq, Facet)]
pub struct CliShapeShowOutput {
    /// Command display or selected shape name.
    pub target: String,
    /// Resolved output identity (None means this command has no declared output).
    pub shape: Option<OutputShape>,
    /// Breadth-first traversal depth.
    pub depth: usize,
    /// Structured descriptions of reachable types.
    pub types: Vec<DescribedShapeType>,
    /// Child names if a command group has no declared output.
    pub child_commands: Vec<String>,
}
impl CliShapeShowOutput {
    /// Terminal rendering of the semantic shape description.
    pub fn render(&self, color: bool) -> String {
        if self.shape.is_some() {
            return crate::shape::render_described_shape_types(&self.types, color);
        }
        let mut text = format!(
            "{} does not declare an output shape.",
            terminal_safe(&self.target)
        );
        if !self.child_commands.is_empty() {
            text.push_str("\nCOMMANDS:\n");
            text.push_str(
                &self
                    .child_commands
                    .iter()
                    .map(|name| format!("  {}", terminal_safe(name)))
                    .collect::<Vec<_>>()
                    .join("\n"),
            );
        }
        text
    }
}
