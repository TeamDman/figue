//! Render the schema once when the script is sourced. The native completer
//! never runs the application or evaluates command text.

use std::collections::HashMap;
use std::fmt::Write;

use heck::ToKebabCase;
use indexmap::IndexSet;

use super::{Shell, collect_flags};
use crate::help::config_override_help_items;
use crate::schema::from_schema::enum_value_names;
use crate::schema::{
    ArgLevelSchema, ArgSchema, ConfigValueSchema, NamedValueMode, Schema, Subcommand, ValueSchema,
};
use crate::shape::ShapeEntry;

pub(super) fn generate(
    schema: &Schema,
    program: &str,
    invoked_as: Option<&str>,
    include_shape: bool,
    builtin: Option<&Subcommand>,
    catalogue: &[ShapeEntry],
) -> String {
    // A configured display name may differ from the actual executable.
    let mut names = IndexSet::new();
    for path in std::iter::once(program).chain(invoked_as) {
        let file = path.rsplit(['/', '\\']).next().unwrap_or_default();
        let stem = file
            .rsplit_once('.')
            .filter(|(_, extension)| extension.eq_ignore_ascii_case("exe"))
            .map_or(file, |(stem, _)| stem);
        if !stem.trim().is_empty() {
            names.insert(stem.to_owned());
            names.insert(format!("{stem}.exe"));
        }
    }
    if names.is_empty() {
        return "# Cannot register completions without a command name.\n".into();
    }

    let mut out = String::from(
        "# Figue native PowerShell completions. Save as a .ps1 file and dot-source it.\n& {\n",
    );
    writeln!(out, "$commandNames = {}", array(names)).unwrap();
    writeln!(out, "$shapeNames = {}", array(shape_names(catalogue))).unwrap();
    out.push_str("$root = ");
    write_level(
        &mut out,
        schema.args(),
        Some(schema),
        include_shape,
        builtin,
    );
    out.push('\n');
    out.push_str(include_str!("powershell.ps1"));
    out.push_str("\n}\n");
    out
}

// A duplicate display name cannot be passed to 'shape show' unqualified.
fn shape_names(catalogue: &[ShapeEntry]) -> impl Iterator<Item = &str> {
    let mut names = HashMap::new();
    let mut qualified = HashMap::new();
    for entry in catalogue {
        *names.entry(entry.name.as_str()).or_insert(0) += 1;
        if let Some(name) = entry.qualified_name.as_deref() {
            *qualified.entry(name).or_insert(0) += 1;
        }
    }
    catalogue.iter().filter_map(move |entry| {
        let name = entry.name.as_str();
        if names[name] == 1 {
            return Some(name);
        }
        entry
            .qualified_name
            .as_deref()
            .filter(|name| qualified[name] == 1)
    })
}

// Emit ASCII even when piped through a legacy Windows code page. Single quotes
// disable interpolation. Encode control characters and non-ASCII (including
// PowerShell's alternative quote delimiters) as a flat array of UTF-16 units.
fn literal(value: &str) -> String {
    if value.bytes().all(|byte| (32..=126).contains(&byte)) {
        return format!("'{}'", value.replace('\'', "''"));
    }
    let units = value
        .encode_utf16()
        .map(|unit| unit.to_string())
        .collect::<Vec<_>>()
        .join(",");
    format!("(-join [char[]]@({units}))")
}

fn array(values: impl IntoIterator<Item = impl AsRef<str>>) -> String {
    let contents = values
        .into_iter()
        .map(|value| literal(value.as_ref()))
        .collect::<Vec<_>>()
        .join(", ");
    format!("@({contents})")
}

fn choices(arg: &ArgSchema) -> String {
    let mut value = arg.cli_value_schema();
    while let ValueSchema::Option { value: inner, .. } | ValueSchema::Vec { element: inner, .. } =
        value
    {
        value = inner;
    }
    if value.is_bool() {
        return "@('true', 'false')".into();
    }
    if let ValueSchema::Leaf(leaf) = value {
        let names = enum_value_names(leaf.shape);
        if names.is_empty() {
            return array(value.enum_variants().unwrap_or_default());
        }
        return array(names);
    }
    "@()".into()
}

fn write_flag(out: &mut String, names: String, mode: &str, choices: String, help: Option<&str>) {
    writeln!(
        out,
        "@{{ Names = {names}; Mode = '{mode}'; Choices = {choices}; Help = {} }}",
        literal(help.unwrap_or_default())
    )
    .unwrap();
}

fn write_config_flags(out: &mut String, schema: &Schema) {
    for config in schema.configs() {
        let Some(name) = config.field_name() else {
            continue;
        };
        let flag = format!("--{}", name.to_kebab_case());
        write_flag(
            out,
            array([&flag]),
            "required",
            "@()".into(),
            config.docs().summary(),
        );
        for item in config_override_help_items(&flag, config) {
            // An arbitrary array index is not a literal flag spelling.
            if item.flag.contains("<INDEX>") {
                continue;
            }
            let (mode, choices) = match item.value.inner_if_option() {
                ConfigValueSchema::Enum(ty) => ("required", array(enum_value_names(ty.shape()))),
                value if value.is_bool() => ("config-bool", "@('true', 'false')".into()),
                _ => ("required", "@()".into()),
            };
            write_flag(out, array([item.flag]), mode, choices, item.help);
        }
    }
}

fn write_level(
    out: &mut String,
    args: &ArgLevelSchema,
    root: Option<&Schema>,
    include_shape: bool,
    builtin: Option<&Subcommand>,
) {
    out.push_str("@{\nFlags = @(\n");
    let completions = root.and_then(|schema| schema.special().completions.as_deref());
    for flag in collect_flags(args, include_shape) {
        let names = std::iter::once(&flag.long)
            .chain(&flag.aliases)
            .map(|name| format!("--{name}"))
            .chain(flag.short.map(|short| format!("-{short}")));
        let shell_option =
            completions.is_some() && flag.arg.map(ArgSchema::insertion_path) == completions;
        let mode = match flag.value_mode {
            NamedValueMode::BoolFlag if flag.arg.is_some() => "bool",
            NamedValueMode::BoolFlag | NamedValueMode::CountedFlag => "switch",
            NamedValueMode::OptionalValue => "optional",
            NamedValueMode::RequiredValue if shell_option => "optional",
            NamedValueMode::RequiredValue => "required",
        };
        write_flag(
            out,
            array(names),
            mode,
            if shell_option {
                array(Shell::NAMES)
            } else {
                flag.arg.map_or_else(|| "@()".into(), choices)
            },
            flag.doc.as_deref(),
        );
    }
    if let Some(schema) = root {
        write_config_flags(out, schema);
    }
    out.push_str(")\nPositionals = @(\n");
    for (_, arg) in args
        .args()
        .iter()
        .filter(|(_, arg)| arg.kind().is_positional())
    {
        writeln!(
            out,
            "@{{ Many = ${}; Choices = {}; Help = {} }}",
            arg.multiple(),
            choices(arg),
            literal(arg.docs().summary().unwrap_or_default()),
        )
        .unwrap();
    }
    out.push_str(")\nCommands = @(\n");
    for sub in args.subcommands().values() {
        write_command(out, sub, false);
    }
    if let Some(sub) = builtin {
        write_command(out, sub, true);
    }
    out.push_str(")\n}");
}

fn write_command(out: &mut String, sub: &Subcommand, builtin: bool) {
    let names = std::iter::once(sub.cli_name().to_owned())
        .chain(sub.aliases().iter().cloned())
        .chain(sub.short().map(|short| short.to_string()));
    write!(
        out,
        "@{{ Names = {}; Help = {}; Builtin = ${builtin}; Level = ",
        array(names),
        literal(sub.docs().summary().unwrap_or_default()),
    )
    .unwrap();
    write_level(out, sub.args(), None, false, None);
    out.push_str(" }\n");
}
