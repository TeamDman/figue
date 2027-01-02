use facet::Facet;
/// Information about a registered output format.
#[derive(Debug, Clone, PartialEq, Eq, Facet)]
pub struct OutputFormatInfo {
    /// Stable kebab-case ID, used by `--output-format`.
    pub id: String,
    /// Human-readable explanation.
    pub description: String,
    /// Content type useful to downstream tools; not a trust guarantee.
    pub media_type: String,
}
