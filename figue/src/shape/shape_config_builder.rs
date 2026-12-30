use std::sync::Arc;

use facet_core::Shape;

use crate::shape::{ShapeConfig, ShapeEntry};

/// Builder for opt-in `--shape` output-shape inspection and top-level `shape`
/// command configuration.
///
/// Obtained through [`ConfigBuilder::shape`](crate::builder::ConfigBuilder::shape).
#[derive(Debug, Default)]
pub struct ShapeConfigBuilder {
    config: ShapeConfig,
}

impl ShapeConfigBuilder {
    /// Create a new shape config builder with [`DEFAULT_SHAPE_DEPTH`](crate::DEFAULT_SHAPE_DEPTH).
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the resolver that maps an active command's input [`Shape`] to its
    /// declared output [`Shape`].
    ///
    /// Calling this enables per-command `--shape` / `--shape=<DEPTH>` inspection.
    /// Returning `None` indicates that the command (or command group) declares
    /// no output shape.
    pub fn resolver<F>(mut self, resolver: F) -> Self
    where
        F: Fn(&'static Shape) -> Option<&'static Shape> + Send + Sync + 'static,
    {
        self.config.resolver = Some(Arc::new(resolver));
        self
    }

    /// Supply a catalogue callback returning domain shapes for the opt-in
    /// top-level `shape` command (`<cli> shape list` and `<cli> shape show <NAME>`).
    ///
    /// Calling this automatically enables the top-level `shape` command. Items
    /// may be `&'static Shape`, `(&str, &'static Shape)`, `(String, &'static Shape)`,
    /// or [`ShapeEntry`].
    pub fn catalogue<F, I, E>(mut self, catalogue: F) -> Self
    where
        F: Fn() -> I + Send + Sync + 'static,
        I: IntoIterator<Item = E>,
        E: Into<ShapeEntry>,
    {
        self.config.catalogue = Some(Arc::new(move || {
            catalogue().into_iter().map(Into::into).collect()
        }));
        self.config.command_enabled = true;
        self
    }

    /// Register a fixed list of domain shapes for the opt-in top-level `shape`
    /// command (`<cli> shape list` and `<cli> shape show <NAME>`).
    ///
    /// Calling this automatically enables the top-level `shape` command. Items
    /// may be `&'static Shape`, `(&str, &'static Shape)`, `(String, &'static Shape)`,
    /// or [`ShapeEntry`].
    pub fn shapes<I, E>(self, shapes: I) -> Self
    where
        I: IntoIterator<Item = E>,
        E: Into<ShapeEntry>,
    {
        let entries: Vec<ShapeEntry> = shapes.into_iter().map(Into::into).collect();
        self.catalogue(move || entries.clone())
    }

    /// Explicitly enable or disable the opt-in top-level `shape` command
    /// (`<cli> shape list` and `<cli> shape show <NAME>`).
    ///
    /// Useful alongside [`Self::resolver`] to expose all resolved command output
    /// shapes via `<cli> shape list` / `shape show` without maintaining a
    /// separate catalogue callback.
    ///
    /// If the CLI's own schema already defines a top-level `shape` subcommand,
    /// the user-defined subcommand always takes precedence.
    pub fn enable_command(mut self, enable: bool) -> Self {
        self.config.command_enabled = enable;
        self
    }

    /// Control whether command output shapes resolved via [`Self::resolver`] are
    /// automatically included in the top-level `shape` command catalogue.
    ///
    /// Defaults to `true`.
    pub fn include_command_output_shapes(mut self, include: bool) -> Self {
        self.config.include_command_output_shapes = include;
        self
    }

    /// Control whether command input/argument shapes discovered from the CLI
    /// schema are automatically included in the top-level `shape` command catalogue.
    ///
    /// Defaults to `false`.
    pub fn include_command_input_shapes(mut self, include: bool) -> Self {
        self.config.include_command_input_shapes = include;
        self
    }

    /// Set the default traversal depth used when `--shape` is passed without `=<N>`
    /// or `shape show` is invoked without `--depth`.
    ///
    /// Values less than `1` are clamped to `1`. Defaults to `2`.
    pub fn default_depth(mut self, depth: usize) -> Self {
        self.config.default_depth = depth.max(1);
        self
    }

    /// Override the built-in renderer with a custom formatter callback.
    ///
    /// The callback receives the resolved [`Shape`] and the effective traversal
    /// depth. Applies to both `--shape` and `<cli> shape show <NAME>`.
    pub fn formatter<F>(mut self, formatter: F) -> Self
    where
        F: Fn(&'static Shape, usize) -> String + Send + Sync + 'static,
    {
        self.config.formatter = Some(Arc::new(formatter));
        self
    }

    /// Build the [`ShapeConfig`].
    pub(crate) fn build(self) -> ShapeConfig {
        self.config
    }
}
