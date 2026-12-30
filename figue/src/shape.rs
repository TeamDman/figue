//! Opt-in `--shape` output-shape inspection, top-level `shape` command, and Facet shape rendering.
//!
//! Consumers can opt into per-command `--shape` / `--shape=<DEPTH>` support and/or
//! the top-level `shape` command (`<cli> shape list`, `<cli> shape show <NAME>`)
//! via [`ConfigBuilder::shape`](crate::builder::ConfigBuilder::shape). When neither
//! is configured, both remain disabled and omitted from help and shell completions.

mod builtin_shape_cli;
mod builtin_shape_command;
mod described_shape_kind;
mod described_shape_member;
mod described_shape_type;
mod shape_config;
mod shape_config_builder;
mod shape_entry;
mod shape_request;

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::sync::Arc;

use facet_core::{ConstTypeId, Shape};
use owo_colors::OwoColorize;

use crate::color::should_use_color;
use crate::schema::{ArgLevelSchema, Schema};

pub(crate) use builtin_shape_cli::builtin_shape_subcommand;
pub(crate) use builtin_shape_command::BuiltinShapeCommand;
pub use described_shape_kind::DescribedShapeKind;
pub use described_shape_member::DescribedShapeMember;
pub use described_shape_type::DescribedShapeType;
pub use shape_config::ShapeConfig;
pub use shape_config_builder::ShapeConfigBuilder;
pub use shape_entry::ShapeEntry;
pub(crate) use shape_request::ShapeRequest;

/// Default breadth-first traversal depth used when `--shape` is passed without `=<N>`
/// or `shape show` is invoked without `--depth`.
pub const DEFAULT_SHAPE_DEPTH: usize = 2;

/// Callback mapping an active command's input [`Shape`] to its declared output [`Shape`].
pub type ShapeResolverFn = Arc<dyn Fn(&'static Shape) -> Option<&'static Shape> + Send + Sync>;

/// Callback returning domain [`ShapeEntry`] values exposed by the opt-in top-level
/// `shape` command (`<cli> shape list` and `<cli> shape show <NAME>`).
pub type ShapeCatalogueFn = Arc<dyn Fn() -> Vec<ShapeEntry> + Send + Sync>;

/// Optional custom formatter rendering a resolved output [`Shape`] at the requested depth.
pub type ShapeFormatterFn = Arc<dyn Fn(&'static Shape, usize) -> String + Send + Sync>;

/// Describe a Facet [`Shape`] and its referenced nested types breadth-first up to `depth`.
///
/// Transparent pointer wrappers (`Arc`, `Box`, `Rc`, `Cow`, `&T`) are unwrapped
/// so they do not consume traversal depth or appear as redundant hops. Recursive
/// and shared types are each described at most once.
pub fn describe_shape(root: &'static Shape, depth: usize) -> Vec<DescribedShapeType> {
    DescribedShapeType::describe(root, depth)
}

/// Render a human-readable description of a Facet [`Shape`] up to `depth`.
///
/// Uses ANSI styling when stdout supports color (matching [`crate::help`]) and
/// plain text when color is disabled or output is redirected.
pub fn generate_shape_description(shape: &'static Shape, depth: usize) -> String {
    let types = describe_shape(shape, depth);
    render_described_shape_types(&types, should_use_color())
}

/// Render structured [`DescribedShapeType`] entries as formatted text.
pub(crate) fn render_described_shape_types(
    types: &[DescribedShapeType],
    use_color: bool,
) -> String {
    let mut out = String::new();

    for (idx, ty) in types.iter().enumerate() {
        if idx > 0 {
            out.push('\n');
        }

        let header_name = if use_color {
            ty.type_name.bold().yellow().to_string()
        } else {
            ty.type_name.clone()
        };
        let kind_label = ty.kind.label();
        let kind_tag = format!("({kind_label})");
        let kind_rendered = if use_color {
            kind_tag.dimmed().to_string()
        } else {
            kind_tag
        };

        let _ = write!(out, "{header_name} {kind_rendered}");
        if let Some(doc) = &ty.doc {
            let doc_rendered = if use_color {
                format!("— {doc}").dimmed().to_string()
            } else {
                format!("— {doc}")
            };
            let _ = write!(out, " {doc_rendered}");
        }
        out.push('\n');

        for member in &ty.members {
            let name_rendered = if use_color {
                member.name.green().to_string()
            } else {
                member.name.clone()
            };
            let _ = write!(out, "  {name_rendered}");

            if let Some(type_name) = &member.type_name {
                let type_rendered = if use_color {
                    type_name.cyan().to_string()
                } else {
                    type_name.clone()
                };
                let _ = write!(out, ": {type_rendered}");
            }

            if let Some(doc) = &member.doc {
                let doc_rendered = if use_color {
                    format!("— {doc}").dimmed().to_string()
                } else {
                    format!("— {doc}")
                };
                let _ = write!(out, " {doc_rendered}");
            }
            out.push('\n');
        }
    }

    if out.ends_with('\n') {
        out.pop();
    }
    out
}

/// Render a clean message when the active command has no resolved output shape.
///
/// When the target command is a command group with child subcommands, lists
/// those subcommands so the caller knows what can be inspected next.
pub(crate) fn render_undeclared_shape_message(
    command_display: &str,
    args: &ArgLevelSchema,
    use_color: bool,
) -> String {
    if !args.has_subcommands() {
        return format!("{command_display} does not declare an output shape.");
    }

    let mut out = String::new();
    let _ = writeln!(
        out,
        "{command_display} is a command group and does not declare an output shape."
    );
    out.push('\n');

    let heading = if use_color {
        "COMMANDS".yellow().bold().to_string()
    } else {
        "COMMANDS".to_string()
    };
    let _ = writeln!(out, "{heading}:");

    for sub in args.subcommands().values() {
        let name = if use_color {
            sub.cli_name().green().to_string()
        } else {
            sub.cli_name().to_string()
        };
        let _ = write!(out, "  {name}");
        if let Some(summary) = sub.docs().summary() {
            let summary = summary.trim();
            if !summary.is_empty() {
                let doc = if use_color {
                    format!("— {summary}").dimmed().to_string()
                } else {
                    format!("— {summary}")
                };
                let _ = write!(out, " {doc}");
            }
        }
        out.push('\n');
    }

    let _ = write!(
        out,
        "\nRun `{command_display} <COMMAND> --shape` to inspect a subcommand's output shape."
    );
    out
}

/// Collect and deduplicate all domain [`ShapeEntry`] values exposed by the
/// opt-in top-level `shape` command, combining explicit catalogue entries with
/// optional auto-discovered command output and input shapes from `schema`.
pub(crate) fn collect_shape_catalogue(
    schema: &Schema,
    root_shape: &'static Shape,
    config: &ShapeConfig,
) -> Vec<ShapeEntry> {
    let mut seen: HashSet<ConstTypeId> = HashSet::new();
    let mut entries = Vec::new();

    let mut push_entry = |entry: ShapeEntry| {
        let unwrapped = described_shape_type::unwrap_transparent_pointers(entry.shape);
        if seen.insert(unwrapped.id) {
            entries.push(ShapeEntry {
                shape: unwrapped,
                ..entry
            });
        }
    };

    if let Some(catalogue) = &config.catalogue {
        for entry in catalogue() {
            push_entry(entry);
        }
    }

    if (config.include_command_output_shapes && config.is_flag_enabled())
        || config.include_command_input_shapes
    {
        let mut command_shapes = vec![root_shape];
        collect_command_shapes_recursive(schema.args(), &mut command_shapes);

        if config.include_command_output_shapes && config.is_flag_enabled() {
            for command_shape in &command_shapes {
                let Some(output_shape) = config.resolve(command_shape) else {
                    continue;
                };
                let named_shapes = described_shape_type::collect_named_domain_shapes(output_shape);
                if named_shapes.is_empty() {
                    push_entry(ShapeEntry::new(output_shape));
                } else {
                    for domain_shape in named_shapes {
                        push_entry(ShapeEntry::new(domain_shape));
                    }
                }
            }
        }

        if config.include_command_input_shapes {
            for command_shape in &command_shapes {
                let unwrapped = described_shape_type::unwrap_transparent_pointers(command_shape);
                if described_shape_type::is_expandable_named_type(unwrapped) {
                    push_entry(ShapeEntry::new(unwrapped));
                }
            }
        }
    }

    entries.sort_by(|a, b| {
        a.name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase())
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.qualified_name.cmp(&b.qualified_name))
    });
    entries
}

fn collect_command_shapes_recursive(args: &ArgLevelSchema, out: &mut Vec<&'static Shape>) {
    for sub in args.subcommands().values() {
        out.push(sub.payload_shape());
        collect_command_shapes_recursive(sub.args(), out);
    }
}

/// Render the output of `<cli> shape list [FILTER]`.
pub(crate) fn render_shape_list(
    program_name: &str,
    entries: &[ShapeEntry],
    filter: Option<&str>,
    use_color: bool,
) -> String {
    let filter_lower = filter.map(str::to_ascii_lowercase);
    let filtered: Vec<&ShapeEntry> = entries
        .iter()
        .filter(|entry| {
            let Some(needle) = filter_lower.as_deref() else {
                return true;
            };
            entry.name.to_ascii_lowercase().contains(needle)
                || entry
                    .qualified_name
                    .as_deref()
                    .is_some_and(|q| q.to_ascii_lowercase().contains(needle))
                || entry
                    .summary
                    .as_deref()
                    .is_some_and(|s| s.to_ascii_lowercase().contains(needle))
        })
        .collect();

    if filtered.is_empty() {
        return match filter {
            Some(pattern) => format!("No shapes matching '{pattern}' for {program_name}."),
            None => format!("No shapes registered for {program_name}."),
        };
    }

    let mut name_counts: HashMap<&str, usize> = HashMap::new();
    for entry in &filtered {
        *name_counts.entry(entry.name.as_str()).or_insert(0) += 1;
    }

    let mut out = String::new();
    for (idx, entry) in filtered.iter().enumerate() {
        if idx > 0 {
            out.push('\n');
        }
        let kind = described_shape_type::classify_shape(entry.shape);
        let name_rendered = if use_color {
            entry.name.green().to_string()
        } else {
            entry.name.clone()
        };
        let kind_tag = format!("({})", kind.label());
        let kind_rendered = if use_color {
            kind_tag.dimmed().to_string()
        } else {
            kind_tag
        };

        let _ = write!(out, "{name_rendered} {kind_rendered}");

        let show_qualified = entry.qualified_name.as_deref().filter(|qualified| {
            *qualified != entry.name
                || name_counts.get(entry.name.as_str()).copied().unwrap_or(0) > 1
        });
        if let Some(qualified) = show_qualified {
            let qualified_tag = format!("[{qualified}]");
            let qualified_rendered = if use_color {
                qualified_tag.dimmed().to_string()
            } else {
                qualified_tag
            };
            let _ = write!(out, " {qualified_rendered}");
        }

        if let Some(summary) = &entry.summary {
            let doc_rendered = if use_color {
                format!("— {summary}").dimmed().to_string()
            } else {
                format!("— {summary}")
            };
            let _ = write!(out, " {doc_rendered}");
        }
    }
    out
}

/// Resolve a `<NAME>` query from `<cli> shape show <NAME>` against `entries`.
pub(crate) fn resolve_shape_entry<'a>(
    entries: &'a [ShapeEntry],
    query: &str,
    program_name: &str,
) -> Result<&'a ShapeEntry, String> {
    // 1. Exact qualified name (case-sensitive, then case-insensitive)
    if let Some(found) = unique_match(entries, |e| e.qualified_name.as_deref() == Some(query))? {
        return Ok(found);
    }
    if let Some(found) = unique_match(entries, |e| {
        e.qualified_name
            .as_deref()
            .is_some_and(|q| q.eq_ignore_ascii_case(query))
    })? {
        return Ok(found);
    }

    // 2. Exact short name (case-sensitive, then case-insensitive)
    if let Some(found) = unique_match(entries, |e| e.name == query)? {
        return Ok(found);
    }
    if let Some(found) = unique_match(entries, |e| e.name.eq_ignore_ascii_case(query))? {
        return Ok(found);
    }

    // 3. `::`-delimited suffix of qualified name (case-sensitive, then case-insensitive)
    let suffix = format!("::{query}");
    if let Some(found) = unique_match(entries, |e| {
        e.qualified_name
            .as_deref()
            .is_some_and(|q| q.ends_with(&suffix))
    })? {
        return Ok(found);
    }
    let suffix_lower = suffix.to_ascii_lowercase();
    if let Some(found) = unique_match(entries, |e| {
        e.qualified_name
            .as_deref()
            .is_some_and(|q| q.to_ascii_lowercase().ends_with(&suffix_lower))
    })? {
        return Ok(found);
    }

    // 4. Not found: suggest closest known shape name if any
    let suggestion = suggest_shape_name(query, entries)
        .map(|best| format!(" (did you mean '{best}'?)"))
        .unwrap_or_default();
    Err(format!(
        "unknown shape '{query}'{suggestion}. Run `{program_name} shape list` to list available shapes."
    ))
}

fn unique_match(
    entries: &[ShapeEntry],
    predicate: impl Fn(&ShapeEntry) -> bool,
) -> Result<Option<&ShapeEntry>, String> {
    let matches: Vec<&ShapeEntry> = entries.iter().filter(|e| predicate(e)).collect();
    match matches.as_slice() {
        [] => Ok(None),
        [single] => Ok(Some(*single)),
        many => {
            let candidates: Vec<String> = many
                .iter()
                .map(|entry| {
                    entry
                        .qualified_name
                        .clone()
                        .unwrap_or_else(|| entry.name.clone())
                })
                .collect();
            Err(format!(
                "ambiguous shape name; matching shapes:\n  {}\nSpecify a qualified name.",
                candidates.join("\n  ")
            ))
        }
    }
}

fn suggest_shape_name<'a>(query: &str, entries: &'a [ShapeEntry]) -> Option<&'a str> {
    let query_lower = query.to_ascii_lowercase();
    let mut best: Option<(f64, &str)> = None;
    for entry in entries {
        for candidate in std::iter::once(entry.name.as_str()).chain(entry.qualified_name.as_deref())
        {
            let score = strsim::jaro_winkler(&query_lower, &candidate.to_ascii_lowercase());
            if score >= 0.78 && best.is_none_or(|(best_score, _)| score > best_score) {
                best = Some((score, candidate));
            }
        }
    }
    best.map(|(_, candidate)| candidate)
}

#[cfg(test)]
mod tests {
    use super::*;
    use facet::Facet;
    use std::borrow::Cow;
    use std::collections::HashMap;
    use std::rc::Rc;
    use std::sync::Arc;

    #[derive(Clone, Facet)]
    #[facet(transparent)]
    struct UserId(String);

    #[derive(Clone, Facet)]
    struct Profile {
        bio: Option<String>,
        website: Option<String>,
    }

    #[derive(Clone, Facet)]
    #[repr(u8)]
    #[allow(dead_code)]
    enum Role {
        Admin,
        Member,
        Guest { expires_at: u64 },
        Delegated(Profile),
    }

    #[derive(Clone, Facet)]
    struct User {
        #[facet(rename = "userId")]
        id: UserId,
        name: String,
        #[facet(sensitive)]
        password_hash: String,
        #[facet(skip)]
        internal_cache: u8,
        role: Role,
        profile: Option<Arc<Profile>>,
        tags: Vec<String>,
        #[allow(clippy::vec_box)]
        attributes: HashMap<String, Vec<Box<Profile>>>,
    }

    #[test]
    fn describes_struct_with_depth_control_and_transparent_pointers() {
        let depth_1 = describe_shape(User::SHAPE, 1);
        assert_eq!(depth_1.len(), 1);
        assert_eq!(depth_1[0].type_name, "User");
        assert_eq!(depth_1[0].kind, DescribedShapeKind::Struct);

        let member_names: Vec<&str> = depth_1[0].members.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(
            member_names,
            vec!["userId", "name", "role", "profile", "tags", "attributes"]
        );
        assert_eq!(
            depth_1[0]
                .members
                .iter()
                .find(|m| m.name == "profile")
                .and_then(|m| m.type_name.as_deref()),
            Some("Option<Profile>")
        );
        assert_eq!(
            depth_1[0]
                .members
                .iter()
                .find(|m| m.name == "attributes")
                .and_then(|m| m.type_name.as_deref()),
            Some("HashMap<String, Vec<Profile>>")
        );

        let depth_2 = describe_shape(User::SHAPE, 2);
        let type_names: Vec<&str> = depth_2.iter().map(|t| t.type_name.as_str()).collect();
        assert_eq!(type_names, vec!["User", "UserId", "Role", "Profile"]);

        let user_id = &depth_2[1];
        assert_eq!(
            user_id.kind,
            DescribedShapeKind::Transparent {
                inner: "String".to_string()
            }
        );

        let role = &depth_2[2];
        assert_eq!(role.kind, DescribedShapeKind::Enum);
        let role_members: Vec<(&str, Option<&str>)> = role
            .members
            .iter()
            .map(|m| (m.name.as_str(), m.type_name.as_deref()))
            .collect();
        assert_eq!(
            role_members,
            vec![
                ("Admin", None),
                ("Member", None),
                ("Guest.expires_at", Some("u64")),
                ("Delegated", Some("Profile")),
            ]
        );
    }

    #[test]
    fn handles_recursive_types_without_infinite_loop() {
        #[derive(Facet)]
        struct TreeNode {
            label: String,
            #[facet(recursive_type)]
            parent: Option<Box<TreeNode>>,
            #[facet(recursive_type)]
            children: Vec<TreeNode>,
        }

        let described = describe_shape(TreeNode::SHAPE, 8);
        assert_eq!(described.len(), 1);
        assert_eq!(described[0].type_name, "TreeNode");
        assert_eq!(
            described[0]
                .members
                .iter()
                .find(|m| m.name == "parent")
                .and_then(|m| m.type_name.as_deref()),
            Some("Option<TreeNode>")
        );
    }

    #[test]
    fn handles_list_of_smart_pointers_and_tuples() {
        #[derive(Clone, Facet)]
        struct Leaf {
            value: u32,
        }

        #[derive(Facet)]
        struct Wrapper {
            rc_leaf: Rc<Leaf>,
            cow_leaf: Cow<'static, Leaf>,
            pair: (String, Arc<Leaf>),
        }

        let list_depth_1 = describe_shape(<Vec<Arc<Wrapper>>>::SHAPE, 1);
        assert_eq!(list_depth_1.len(), 1);
        assert_eq!(list_depth_1[0].type_name, "Vec<Wrapper>");
        assert_eq!(list_depth_1[0].members[0].name, "item");
        assert_eq!(
            list_depth_1[0].members[0].type_name.as_deref(),
            Some("Wrapper")
        );

        let list_depth_2 = describe_shape(<Vec<Arc<Wrapper>>>::SHAPE, 2);
        assert_eq!(list_depth_2.len(), 2);
        assert_eq!(list_depth_2[1].type_name, "Wrapper");
        assert_eq!(
            list_depth_2[1]
                .members
                .iter()
                .find(|m| m.name == "pair")
                .and_then(|m| m.type_name.as_deref()),
            Some("(String, Leaf)")
        );

        let list_depth_3 = describe_shape(<Vec<Arc<Wrapper>>>::SHAPE, 3);
        assert_eq!(list_depth_3.len(), 3);
        assert_eq!(list_depth_3[2].type_name, "Leaf");
    }

    #[test]
    fn handles_proxy_types() {
        #[derive(Facet)]
        #[facet(proxy = String)]
        struct CustomToken {
            raw: String,
        }

        impl TryFrom<String> for CustomToken {
            type Error = String;
            fn try_from(raw: String) -> Result<Self, Self::Error> {
                Ok(Self { raw })
            }
        }

        impl TryFrom<&CustomToken> for String {
            type Error = String;
            fn try_from(token: &CustomToken) -> Result<Self, Self::Error> {
                Ok(token.raw.clone())
            }
        }

        let described = describe_shape(CustomToken::SHAPE, 2);
        assert_eq!(described.len(), 1);
        assert_eq!(described[0].type_name, "CustomToken");
        assert_eq!(
            described[0].kind,
            DescribedShapeKind::Proxy {
                proxy: "String".to_string()
            }
        );
        assert!(described[0].members.is_empty());
    }

    #[test]
    fn plain_text_rendering_contains_no_ansi_escapes() {
        let rendered = render_described_shape_types(&describe_shape(User::SHAPE, 2), false);
        assert_eq!(rendered, strip_ansi_escapes::strip_str(&rendered));
        assert!(rendered.contains("User (struct)"));
        assert!(rendered.contains("userId: UserId"));
        assert!(rendered.contains("UserId (transparent -> String)"));
        assert!(rendered.contains("Role (enum)"));
        assert!(rendered.contains("Profile (struct)"));
    }
}
