use facet::Facet;
/// Known source checkout state captured at build time (not runtime).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Facet)]
#[repr(u8)]
#[facet(rename_all = "kebab-case")]
pub enum CliWorktreeState {
    /// Build source matched a clean checkout.
    Clean,
    /// Build included local changes.
    Dirty,
    /// State was not recorded or could not be determined.
    Unknown,
}
