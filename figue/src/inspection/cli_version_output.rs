use super::CliBuildMetadata;
use crate::output::terminal_safe;
use facet::Facet;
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
