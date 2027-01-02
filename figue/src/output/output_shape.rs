use facet::Facet;
/// The canonical shape key attached to an explicitly boxed result.
#[derive(Debug, Clone, PartialEq, Eq, Facet)]
pub struct OutputShape {
    /// Canonical or module-qualified semantic type name.
    pub name: String,
    /// Resolved Taxon structural schema ID (hex), never a provisional ID.
    /// None if the shape cannot be projected without a dynamic fallback.
    pub taxon_schema_id: Option<String>,
}
impl OutputShape {
    /// Derive a shape identity from real Facet metadata.
    pub fn of<T: Facet<'static>>() -> Self {
        Self::from_shape(T::SHAPE)
    }

    /// Project the full reachable graph and resolve all provisional IDs.
    pub fn from_shape(shape: &'static facet_core::Shape) -> Self {
        let entry = crate::ShapeEntry::new(shape);
        let graph = facet_core::taxon_bridge::schemas_of(shape);
        // Dynamic is also the bridge's opaque fallback. Be conservative: do not
        // advertise a structural identity as exact when this distinction is lost.
        let taxon_schema_id = if graph.iter().any(|s| matches!(s.kind, taxon::Kind::Dynamic)) {
            None
        } else {
            taxon::resolve_ids(graph).first().map(|s| s.id.to_string())
        };
        Self {
            name: entry.qualified_name.unwrap_or(entry.name),
            taxon_schema_id,
        }
    }
}
