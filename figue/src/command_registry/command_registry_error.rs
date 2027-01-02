use std::fmt;
/// A registry error (invalid/duplicate registration, or schema composition).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandRegistryError(pub(super) String);
impl fmt::Display for CommandRegistryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for CommandRegistryError {}
