//! Runtime registration of independent typed command families. Dispatch,
//! effects, authorization and asynchronous execution remain host-owned.
mod command_family;
mod command_registry_error;
mod family_value;
mod registered_invocation;
mod registry;
mod selected_family;

pub use command_family::CommandFamily;
pub use command_registry_error::CommandRegistryError;
pub use registered_invocation::RegisteredInvocation;
pub use registry::CommandRegistry;
pub use selected_family::SelectedFamily;
