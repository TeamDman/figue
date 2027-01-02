use super::family_value::FamilyValue;
use facet_core::Shape;
use facet_reflect::Peek;
/// Type-erased, typed family payload. Hosts can dispatch on a canonical name,
/// downcast to the declared Rust type, or inspect it with Facet.
pub struct SelectedFamily {
    pub(super) name: String,
    pub(super) shape: &'static Shape,
    pub(super) value: Box<dyn FamilyValue>,
}

impl SelectedFamily {
    /// Canonical family name (regardless of the spelling used to invoke it).
    pub fn name(&self) -> &str {
        &self.name
    }
    /// The family argument shape.
    pub fn shape(&self) -> &'static Shape {
        self.shape
    }
    /// Borrow the argument value with Facet reflection.
    pub fn peek(&self) -> Peek<'_, 'static> {
        self.value.peek()
    }
    /// Recover the typed payload if the requested type is correct.
    pub fn downcast_ref<T: 'static>(&self) -> Option<&T> {
        self.value.any().downcast_ref()
    }
}
