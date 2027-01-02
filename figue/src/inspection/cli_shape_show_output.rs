use crate::output::terminal_safe;
use crate::{DescribedShapeType, OutputShape};
use facet::Facet;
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
