use facet::Facet;
/// A typed help argument with effective spellings at this command level.
#[derive(Debug, Clone, PartialEq, Eq, Facet)]
pub struct CliHelpArgument {
    /// Effective option spellings, including aliases and short forms.
    pub spellings: Vec<String>,
    /// Facet argument's wire type identifier.
    pub value_type: String,
    /// Human-facing placeholder when a value is accepted.
    pub value_label: Option<String>,
    /// True if the option takes an optional rather than required value.
    pub optional_value: bool,
    /// True for positional operands.
    pub positional: bool,
    /// True if a value is required for successful invocation.
    pub required: bool,
    /// True for repeated values or counted flags.
    pub multiple: bool,
    /// Default shown to the user, when declared.
    pub default_value: Option<String>,
    /// Enumerated accepted values, if applicable.
    pub enum_values: Vec<String>,
    /// First doc paragraph.
    pub summary: Option<String>,
    /// Subsequent documentation.
    pub details: Option<String>,
}
