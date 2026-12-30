use crate::driver::LayerOutput;
use crate::shape::{BuiltinShapeCommand, ShapeRequest};

/// CLI layer values and metadata needed before the driver's special exits.
pub(crate) struct CliParseOutput {
    pub layer: LayerOutput,
    /// A token matched neither a subcommand nor a positional at a command level.
    /// Help must not describe a partial path recovered after that token.
    pub invalid_subcommand_path: bool,
    /// Valid `--shape` / `--shape=<N>` inspection request when `--shape` is enabled.
    pub shape_request: Option<ShapeRequest>,
    /// A `--shape=<...>` flag was given an invalid depth argument.
    pub invalid_shape_arg: bool,
    /// Parsed opt-in top-level `shape` command (`shape list` / `shape show`), if invoked.
    pub shape_command: Option<BuiltinShapeCommand>,
}
