use super::CliHelpArgument;
use facet::Facet;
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
