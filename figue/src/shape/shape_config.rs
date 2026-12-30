use std::fmt;

use facet_core::Shape;

use crate::shape::{
    DEFAULT_SHAPE_DEPTH, ShapeCatalogueFn, ShapeFormatterFn, ShapeResolverFn,
    generate_shape_description,
};

/// Configuration for opt-in `--shape` output-shape inspection and the opt-in
/// top-level `shape` command (`<cli> shape list`, `<cli> shape show <NAME>`).
///
/// Configure via [`ConfigBuilder::shape`](crate::builder::ConfigBuilder::shape).
/// When neither [`resolver`](Self::resolver) nor [`command_enabled`](Self::command_enabled)
/// is set, both `--shape` and the top-level `shape` command stay disabled and
/// omitted from help output and shell completions.
#[derive(Clone)]
pub struct ShapeConfig {
    /// Resolver mapping the active command's input [`Shape`] to its output [`Shape`].
    ///
    /// When `Some`, enables per-command `--shape` / `--shape=<DEPTH>` inspection.
    pub resolver: Option<ShapeResolverFn>,
    /// Optional catalogue callback supplying domain shapes for `<cli> shape list`
    /// and `<cli> shape show <NAME>`.
    pub catalogue: Option<ShapeCatalogueFn>,
    /// Whether the opt-in top-level `shape` command (`shape list`, `shape show`) is enabled.
    pub command_enabled: bool,
    /// Whether to automatically include command output shapes resolved through
    /// [`Self::resolver`] in the top-level `shape` command catalogue.
    pub include_command_output_shapes: bool,
    /// Whether to automatically include command input/argument shapes discovered
    /// from the CLI schema in the top-level `shape` command catalogue.
    pub include_command_input_shapes: bool,
    /// Default traversal depth when `--shape` is passed without `=<N>` or
    /// `shape show` is invoked without `--depth`.
    pub default_depth: usize,
    /// Optional custom formatter overriding [`generate_shape_description`].
    pub formatter: Option<ShapeFormatterFn>,
}

impl Default for ShapeConfig {
    fn default() -> Self {
        Self {
            resolver: None,
            catalogue: None,
            command_enabled: false,
            include_command_output_shapes: true,
            include_command_input_shapes: false,
            default_depth: DEFAULT_SHAPE_DEPTH,
            formatter: None,
        }
    }
}

impl fmt::Debug for ShapeConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ShapeConfig")
            .field("resolver", &self.resolver.as_ref().map(|_| "<fn>"))
            .field("catalogue", &self.catalogue.as_ref().map(|_| "<fn>"))
            .field("command_enabled", &self.command_enabled)
            .field(
                "include_command_output_shapes",
                &self.include_command_output_shapes,
            )
            .field(
                "include_command_input_shapes",
                &self.include_command_input_shapes,
            )
            .field("default_depth", &self.default_depth)
            .field("formatter", &self.formatter.as_ref().map(|_| "<fn>"))
            .finish()
    }
}

impl ShapeConfig {
    /// Returns `true` when either `--shape` flag inspection or the top-level
    /// `shape` command is enabled.
    pub fn is_enabled(&self) -> bool {
        self.is_flag_enabled() || self.is_command_enabled()
    }

    /// Returns `true` when per-command `--shape` / `--shape=<N>` inspection is enabled.
    pub fn is_flag_enabled(&self) -> bool {
        self.resolver.is_some()
    }

    /// Returns `true` when the opt-in top-level `shape` command (`shape list` /
    /// `shape show <NAME>`) is enabled.
    pub fn is_command_enabled(&self) -> bool {
        self.command_enabled
    }

    /// Resolve a command's input [`Shape`] to its declared output [`Shape`].
    pub fn resolve(&self, command_shape: &'static Shape) -> Option<&'static Shape> {
        self.resolver
            .as_ref()
            .and_then(|resolver| resolver(command_shape))
    }

    /// Render a resolved output [`Shape`] using either the configured custom
    /// formatter or the built-in [`generate_shape_description`] renderer.
    pub fn format(&self, output_shape: &'static Shape, depth: usize) -> String {
        if let Some(formatter) = &self.formatter {
            formatter(output_shape, depth)
        } else {
            generate_shape_description(output_shape, depth)
        }
    }
}
