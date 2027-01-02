use super::OutputShape;
use facet::Facet;
/// A typed result and its shape. Only emitted by explicitly boxed formats.
#[derive(Debug, Clone, Facet)]
pub struct OutputReceipt<T> {
    /// Type identity.
    pub shape: OutputShape,
    /// Unaltered typed value.
    pub value: T,
}
