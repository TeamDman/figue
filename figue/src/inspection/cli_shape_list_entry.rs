use crate::OutputShape;
use facet::Facet;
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
