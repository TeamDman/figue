use facet::Facet;
use figue_attrs as args;

use crate::schema::{Schema, Subcommand};

/// Inspect domain data shapes.
#[derive(Facet)]
#[allow(dead_code)]
pub(crate) struct BuiltinShapeCli {
    #[facet(args::subcommand)]
    command: BuiltinShapeCliCommand,
}

#[derive(Facet)]
#[repr(u8)]
#[allow(dead_code)]
pub(crate) enum BuiltinShapeCliCommand {
    /// List available domain shapes.
    List {
        /// Optional case-insensitive substring filter.
        #[facet(args::positional, default)]
        filter: Option<String>,
    },
    /// Show the fields and nested types of a domain shape.
    Show {
        /// Shape name or qualified type path.
        #[facet(args::positional)]
        name: String,
        /// Traversal depth for expanding nested types.
        #[facet(args::named, args::short = 'd', args::label = "DEPTH")]
        depth: Option<usize>,
    },
}

/// Build the synthetic [`Subcommand`] schema representing the opt-in top-level
/// `shape` command for help rendering and shell completion generation.
pub(crate) fn builtin_shape_subcommand(default_depth: usize) -> Subcommand {
    let schema =
        Schema::from_shape(BuiltinShapeCli::SHAPE).expect("built-in shape schema is valid");
    Subcommand::from_builtin_shape_schema(BuiltinShapeCli::SHAPE, schema, default_depth)
}
