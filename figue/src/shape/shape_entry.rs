use facet_core::Shape;

use crate::schema::from_schema::docs_from_lines;
use crate::shape::described_shape_type::{display_type_name, unwrap_transparent_pointers};

/// A domain shape entry exposed by the opt-in top-level `shape` command
/// (`<cli> shape list` and `<cli> shape show <NAME>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShapeEntry {
    /// Primary display name (defaults to the shape's concise display type name).
    pub name: String,
    /// Optional module-qualified type path (defaults to `<module_path>::<name>` when available).
    pub qualified_name: Option<String>,
    /// Optional first-paragraph doc summary from Facet metadata.
    pub summary: Option<String>,
    /// Static Facet shape metadata.
    pub shape: &'static Shape,
}

impl ShapeEntry {
    /// Create a [`ShapeEntry`] from a Facet [`Shape`], deriving its display name,
    /// optional module-qualified name, and doc summary from Facet metadata.
    pub fn new(shape: &'static Shape) -> Self {
        let shape = unwrap_transparent_pointers(shape);
        let name = display_type_name(shape);
        let qualified_name = shape
            .module_path
            .filter(|module| !module.is_empty())
            .map(|module| format!("{module}::{name}"));
        let summary = docs_from_lines(shape.doc)
            .summary()
            .map(str::trim)
            .filter(|summary| !summary.is_empty())
            .map(str::to_owned);
        Self {
            name,
            qualified_name,
            summary,
            shape,
        }
    }

    /// Override the primary display name for this entry.
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }

    /// Override the qualified name for this entry.
    pub fn with_qualified_name(mut self, qualified_name: impl Into<String>) -> Self {
        self.qualified_name = Some(qualified_name.into());
        self
    }

    /// Override the short doc summary for this entry.
    pub fn with_summary(mut self, summary: impl Into<String>) -> Self {
        self.summary = Some(summary.into());
        self
    }
}

impl From<&'static Shape> for ShapeEntry {
    fn from(shape: &'static Shape) -> Self {
        Self::new(shape)
    }
}

impl From<(&str, &'static Shape)> for ShapeEntry {
    fn from((name, shape): (&str, &'static Shape)) -> Self {
        Self::new(shape).with_name(name)
    }
}

impl From<(String, &'static Shape)> for ShapeEntry {
    fn from((name, shape): (String, &'static Shape)) -> Self {
        Self::new(shape).with_name(name)
    }
}
