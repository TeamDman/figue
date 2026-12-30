/// Parsed `--shape` / `--shape=<N>` meta-flag request from CLI parsing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ShapeRequest {
    /// Explicit positive traversal depth from `--shape=<N>`, or `None` to use
    /// [`ShapeConfig::default_depth`](crate::ShapeConfig::default_depth).
    pub depth: Option<usize>,
}
