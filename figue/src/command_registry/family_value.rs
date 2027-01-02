use facet_core::Facet;
use facet_reflect::Peek;
use std::any::Any;
pub(super) trait FamilyValue: Send + Sync {
    fn any(&self) -> &dyn Any;
    fn peek(&self) -> Peek<'_, 'static>;
}

impl<T: Facet<'static> + Send + Sync + 'static> FamilyValue for T {
    fn any(&self) -> &dyn Any {
        self
    }
    fn peek(&self) -> Peek<'_, 'static> {
        Peek::new(self)
    }
}
