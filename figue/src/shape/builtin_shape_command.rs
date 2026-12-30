use crate::span::Span;

/// Parsed invocation of the opt-in top-level `shape` command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum BuiltinShapeCommand {
    /// Show help for `shape`, `shape list`, or `shape show`.
    Help {
        /// Optional child subcommand (`"list"` or `"show"`).
        subcommand: Option<&'static str>,
    },
    /// List domain shapes exposed by this CLI.
    List {
        /// Optional case-insensitive substring filter.
        filter: Option<String>,
    },
    /// Show the structure of one domain shape by name or qualified path.
    Show {
        /// Requested shape name or qualified path.
        name: String,
        /// Span of the `<NAME>` token in the CLI input, if available.
        name_span: Option<Span>,
        /// Optional explicit traversal depth override (`--depth <N>` / `-d <N>`).
        depth: Option<usize>,
    },
}
