use super::CliHelpArgument;
use facet::Facet;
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
