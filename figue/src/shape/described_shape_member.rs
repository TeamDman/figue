/// A named field, enum variant, tuple element, or container component in a
/// [`DescribedShapeType`](crate::DescribedShapeType).
#[derive(Debug, Clone, PartialEq, Eq, facet::Facet)]
pub struct DescribedShapeMember {
    /// Member name: serialized field name, variant name (or `Variant.field`),
    /// tuple index, or container role (`item`, `key`, `value`, `Some`, `Ok`, `Err`).
    pub name: String,
    /// Human-readable display type name, or `None` for unit enum variants.
    pub type_name: Option<String>,
    /// Optional first-paragraph doc summary from Facet metadata.
    pub doc: Option<String>,
}

impl DescribedShapeMember {
    /// Create a new described shape member.
    pub(crate) fn new(name: String, type_name: Option<String>, doc: Option<String>) -> Self {
        Self {
            name,
            type_name,
            doc,
        }
    }
}
