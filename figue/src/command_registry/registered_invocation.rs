use super::SelectedFamily;
/// Parsed host arguments and optional independently typed selected command.
pub struct RegisteredInvocation<T> {
    /// Host's own typed CLI and configuration fields.
    pub host: T,
    /// Registered command-family payload; absent for static host commands.
    pub family: Option<SelectedFamily>,
}
