use super::CliWorktreeState;
use facet::Facet;
/// Optional typed build metadata supplied by the application. Missing fields
/// are not invented by Figue; source identity should describe the actual build.
#[derive(Debug, Clone, Default, PartialEq, Eq, Facet)]
pub struct CliBuildMetadata {
    /// Semantic package version.
    pub semver: Option<String>,
    /// Repository URL (without credentials).
    pub git_url: Option<String>,
    /// Full Git object ID.
    pub git_revision: Option<String>,
    /// Branch name if the source was on a named branch.
    pub git_branch: Option<String>,
    /// Checkout state at build time.
    pub worktree_state: Option<CliWorktreeState>,
    /// Build timestamp (RFC 3339).
    pub built_at: Option<String>,
}
