use super::CliShapeListEntry;
use super::presentation::style_name;
use crate::output::terminal_safe;
use facet::Facet;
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
