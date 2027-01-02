use super::family_value::FamilyValue;
use crate::{ConfigValue, ConfigValueDeserializeError};
use facet_core::Shape;
/// A typed mount declaration. It contributes arguments, not an executor.
pub struct CommandFamily {
    pub(super) name: String,
    pub(super) aliases: Vec<String>,
    pub(super) shape: &'static Shape,
    pub(super) decode:
        fn(&ConfigValue) -> Result<Box<dyn FamilyValue>, ConfigValueDeserializeError>,
}

impl CommandFamily {
    /// Canonical command path segment.
    pub fn name(&self) -> &str {
        &self.name
    }
    /// Alternate command spellings.
    pub fn aliases(&self) -> &[String] {
        &self.aliases
    }
    /// Static Facet argument shape used for schema mounting and decoding.
    pub fn shape(&self) -> &'static Shape {
        self.shape
    }
}
