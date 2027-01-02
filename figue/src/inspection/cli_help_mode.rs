use facet::Facet;
/// Mode describing the requested help. Short remains a list of command paths.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Facet)]
#[repr(u8)]
#[facet(rename_all = "kebab-case")]
pub enum CliHelpMode {
    /// Help for one command or command group.
    Command,
    /// Recursive command catalogue containing each invokable command.
    List,
    /// Recursive command paths only.
    Short,
}
