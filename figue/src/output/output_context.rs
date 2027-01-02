/// Explicit host output destination/capability. Figue does not inspect stdout
/// or alter process-global color settings in the renderer.
#[derive(Debug, Clone, Copy, Default)]
pub struct OutputContext {
    /// True if the writer is an interactive terminal.
    pub is_terminal: bool,
    /// True if host's automatic color policy permits styling.
    pub color: bool,
}
