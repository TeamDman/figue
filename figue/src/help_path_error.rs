use std::fmt;

/// A command path segment that cannot be resolved by the schema.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HelpPathError {
    /// Unrecognized effective name, canonical command, or alias.
    pub segment: String,
    /// Canonical parent path successfully resolved before the error.
    pub parent: Vec<String>,
}
impl fmt::Display for HelpPathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unknown help command segment {:?}", self.segment)?;
        if !self.parent.is_empty() {
            write!(f, " under {}", self.parent.join(" "))?;
        }
        Ok(())
    }
}
impl std::error::Error for HelpPathError {}
