//! Shell completion script generation for command-line interfaces.
//!
//! Generate Bash, Zsh, Fish and PowerShell completions from Facet schemas.

mod powershell;

use heck::ToKebabCase;
use std::string::String;
use std::vec::Vec;

use crate::schema::{ArgLevelSchema, ArgSchema, NamedValueMode, Schema, Subcommand};
use crate::shape::{ShapeConfig, builtin_shape_subcommand};

/// Supported shells for completion generation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, facet::Facet)]
#[repr(u8)]
pub enum Shell {
    /// Bash shell
    Bash,
    /// Zsh shell
    Zsh,
    /// Fish shell
    Fish,
    /// Windows PowerShell and PowerShell Core (`powershell` or `pwsh`).
    #[facet(rename = "powershell", alias = "pwsh")]
    PowerShell,
}

impl Shell {
    pub(crate) const NAMES: [&str; 5] = ["bash", "zsh", "fish", "powershell", "pwsh"];

    pub(crate) fn from_name(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "bash" => Some(Self::Bash),
            "zsh" => Some(Self::Zsh),
            "fish" => Some(Self::Fish),
            "powershell" | "pwsh" => Some(Self::PowerShell),
            _ => None,
        }
    }

    /// Detect the current shell using environment variables.
    ///
    /// Prefer an explicit shell when `SHELL` describes a different login shell.
    /// `PSModulePath` alone is inherited by other programs on Windows.
    pub fn detect() -> Option<Self> {
        use std::env::var;
        let shell = var("SHELL").unwrap_or_default();
        if Self::is_powershell(&shell) {
            Some(Self::PowerShell)
        } else if shell.ends_with("bash") || var("BASH_VERSION").is_ok_and(|ver| !ver.is_empty()) {
            Some(Self::Bash)
        } else if shell.ends_with("fish") || var("FISH_VERSION").is_ok_and(|ver| !ver.is_empty()) {
            Some(Self::Fish)
        } else if shell.ends_with("zsh") || var("ZSH_VERSION").is_ok_and(|ver| !ver.is_empty()) {
            Some(Self::Zsh)
        } else {
            None
        }
    }

    fn is_powershell(shell: &str) -> bool {
        let file = shell
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        let name = file.strip_suffix(".exe").unwrap_or(&file);
        Self::from_name(name) == Some(Self::PowerShell)
    }
}

/// Generate shell completion script for a shape.
///
/// This is a convenience function that builds a Schema internally.
/// If you already have a Schema, use [generate_completions_for_schema] instead.
pub fn generate_completions_for_shape(
    shape: &'static facet_core::Shape,
    shell: Shell,
    program_name: &str,
) -> String {
    let schema = match Schema::from_shape(shape) {
        Ok(s) => s,
        Err(_) => {
            // Keep untrusted program names out of executable script comments.
            return "# Could not generate completions for this schema\n".to_owned();
        }
    };

    generate_completions_for_schema(&schema, shell, program_name)
}

/// Generate shell completion script from a schema.
pub fn generate_completions_for_schema(
    schema: &Schema,
    shell: Shell,
    program_name: &str,
) -> String {
    generate_completions_for_schema_with_shape(schema, shell, program_name, None, None)
}

/// Generate shell completion script from a schema, optionally including the
/// opt-in `--shape` flag and/or top-level `shape` command.
pub(crate) fn generate_completions_for_schema_with_shape(
    schema: &Schema,
    shell: Shell,
    program_name: &str,
    invoked_as: Option<&str>,
    shape: Option<(&ShapeConfig, &'static facet_core::Shape)>,
) -> String {
    let shape_config = shape.map(|(config, _)| config);
    let include_shape_flag = shape_config.is_some_and(ShapeConfig::is_flag_enabled);
    let builtin_shape_sub = shape_config
        .filter(|config| {
            config.is_command_enabled() && schema.args().find_subcommand("shape").is_none()
        })
        .map(|config| builtin_shape_subcommand(config.default_depth));
    let completion_schema = schema.with_version_completion();
    match shell {
        Shell::Bash => generate_bash(
            completion_schema.args(),
            program_name,
            include_shape_flag,
            builtin_shape_sub.as_ref(),
        ),
        Shell::Zsh => generate_zsh(
            completion_schema.args(),
            program_name,
            include_shape_flag,
            builtin_shape_sub.as_ref(),
        ),
        Shell::Fish => generate_fish(
            completion_schema.args(),
            program_name,
            include_shape_flag,
            builtin_shape_sub.as_ref(),
        ),
        Shell::PowerShell => {
            let catalogue = match (shape, &builtin_shape_sub) {
                (Some((config, root)), Some(_)) => {
                    crate::shape::collect_shape_catalogue(schema, root, config)
                }
                _ => Vec::new(),
            };
            powershell::generate(
                &completion_schema,
                program_name,
                invoked_as,
                include_shape_flag,
                builtin_shape_sub.as_ref(),
                &catalogue,
            )
        }
    }
}

// === Bash Completion ===

fn generate_bash(
    args: &ArgLevelSchema,
    program_name: &str,
    include_shape: bool,
    builtin_shape_sub: Option<&Subcommand>,
) -> String {
    let mut out = String::new();

    // Generate the main completion function
    generate_bash_function(
        &mut out,
        args,
        program_name,
        &[],
        include_shape,
        builtin_shape_sub,
    );

    // Generate subcommand functions recursively
    generate_bash_subcommand_functions(&mut out, args, program_name, &[], include_shape);
    if let Some(sub) = builtin_shape_sub {
        let sub_path = [sub.cli_name()];
        generate_bash_function(&mut out, sub.args(), program_name, &sub_path, false, None);
        generate_bash_subcommand_functions(&mut out, sub.args(), program_name, &sub_path, false);
    }

    // Register the completion
    out.push_str(&format!("complete -F _{program_name} {program_name}\n"));

    out
}

fn generate_bash_function(
    out: &mut String,
    args: &ArgLevelSchema,
    program_name: &str,
    path: &[&str],
    include_shape: bool,
    extra_subcommand: Option<&Subcommand>,
) {
    let func_name = if path.is_empty() {
        program_name.to_string()
    } else {
        format!("{}_{}", program_name, path.join("_").replace('-', "_"))
    };

    let (flags, subcommands) = collect_options(args, include_shape, extra_subcommand);

    out.push_str(&format!(
        r#"_{func_name}() {{
    local cur prev words cword
    _init_completion || return

"#
    ));

    // Build flags string
    if !flags.is_empty() {
        out.push_str("    local flags=\"");
        let mut first = true;
        for flag in &flags {
            for long_name in std::iter::once(&flag.long).chain(flag.aliases.iter()) {
                if !first {
                    out.push(' ');
                }
                first = false;
                out.push_str(&format!("--{long_name}"));
            }
            if let Some(short) = flag.short {
                if !first {
                    out.push(' ');
                }
                first = false;
                out.push_str(&format!("-{short}"));
            }
        }
        out.push_str("\"\n");
    } else {
        out.push_str("    local flags=\"\"\n");
    }

    // Build commands string
    if !subcommands.is_empty() {
        out.push_str("    local commands=\"");
        let command_names: Vec<&str> = subcommands.iter().flat_map(|cmd| cmd.all_names()).collect();
        for (i, cmd) in command_names.iter().enumerate() {
            if i > 0 {
                out.push(' ');
            }
            out.push_str(cmd);
        }
        out.push_str("\"\n");
    } else {
        out.push_str("    local commands=\"\"\n");
    }

    // Handle flags that take values
    let value_flags: Vec<_> = flags
        .iter()
        .filter(|f| matches!(f.value_mode, NamedValueMode::RequiredValue))
        .collect();
    if !value_flags.is_empty() {
        out.push_str("\n    case \"$prev\" in\n");
        for flag in &value_flags {
            let mut cases = std::iter::once(&flag.long)
                .chain(flag.aliases.iter())
                .map(|long_name| format!("--{long_name}"))
                .collect::<Vec<_>>();
            if let Some(short) = flag.short {
                cases.push(format!("-{short}"));
            }
            if let Some(choices) = format_choices(flag) {
                out.push_str(&format!(
                    "        {})\n            COMPREPLY=( $(compgen -W '{}' -- \"$cur\") )\n            return\n            ;;\n",
                    cases.join("|"), choices.join(" ")
                ));
            } else {
                out.push_str(&format!(
                    "        {})\n            # Value expected, provide default file completion\n            return\n            ;;\n",
                    cases.join("|")
                ));
            }
        }
        out.push_str("    esac\n");
    }

    if !subcommands.is_empty() {
        // Find the subcommand position and dispatch
        out.push_str(&format!(
            r#"
    # Find the subcommand
    local cmd_idx={}
    local cmd=""
    for ((i=1; i < cword; i++)); do
        case "${{words[i]}}" in
            -*)
                # Skip flags
"#,
            path.len() + 1
        ));

        // Skip flags that take values (they consume the next argument)
        if !value_flags.is_empty() {
            out.push_str("                case \"${words[i]}\" in\n");
            for flag in &value_flags {
                let mut cases = std::iter::once(&flag.long)
                    .chain(flag.aliases.iter())
                    .map(|long_name| format!("--{long_name}"))
                    .collect::<Vec<_>>();
                if let Some(short) = flag.short {
                    cases.push(format!("-{short}"));
                }
                out.push_str(&format!(
                    "                    {}) ((i++)) ;;\n",
                    cases.join("|")
                ));
            }
            out.push_str("                esac\n");
        }

        out.push_str(
            r#"                ;;
            *)
                cmd="${words[i]}"
                cmd_idx=$i
                break
                ;;
        esac
    done

    # If we're past the subcommand, dispatch to subcommand completer
    if [[ -n "$cmd" && $cword -gt $cmd_idx ]]; then
        case "$cmd" in
"#,
        );

        for cmd in &subcommands {
            let sub_func = if path.is_empty() {
                format!("{}_{}", program_name, cmd.name.replace('-', "_"))
            } else {
                format!("{}_{}", func_name, cmd.name.replace('-', "_"))
            };
            let case_patterns = cmd.all_names().collect::<Vec<_>>().join("|");
            out.push_str(&format!(
                "            {})\n                _{sub_func}\n                return\n                ;;\n",
                case_patterns
            ));
        }

        out.push_str(
            r#"        esac
    fi

    # Complete flags or subcommands
    if [[ "$cur" == -* ]]; then
        COMPREPLY=($(compgen -W "$flags" -- "$cur"))
    else
        COMPREPLY=($(compgen -W "$commands" -- "$cur"))
    fi
}

"#,
        );
    } else {
        // No subcommands, just complete flags
        out.push_str(
            r#"
    if [[ "$cur" == -* ]]; then
        COMPREPLY=($(compgen -W "$flags" -- "$cur"))
    fi
}

"#,
        );
    }
}

fn generate_bash_subcommand_functions(
    out: &mut String,
    args: &ArgLevelSchema,
    program_name: &str,
    path: &[&str],
    include_shape: bool,
) {
    for (_, sub) in args.subcommands() {
        let mut new_path = path.to_vec();
        new_path.push(sub.cli_name());
        generate_bash_function(
            out,
            sub.args(),
            program_name,
            &new_path,
            include_shape,
            None,
        );
        generate_bash_subcommand_functions(out, sub.args(), program_name, &new_path, include_shape);
    }
}

// === Zsh Completion ===

fn generate_zsh(
    args: &ArgLevelSchema,
    program_name: &str,
    include_shape: bool,
    builtin_shape_sub: Option<&Subcommand>,
) -> String {
    let mut out = String::new();

    // Header with compdef directive
    out.push_str(&format!("#compdef {program_name}\n\n"));

    // Generate the main completion function
    generate_zsh_function(
        &mut out,
        args,
        program_name,
        program_name,
        include_shape,
        builtin_shape_sub,
    );

    // Generate subcommand helper functions
    generate_zsh_subcommand_helpers(&mut out, args, program_name, include_shape);
    if let Some(sub) = builtin_shape_sub {
        let func_name = format!("{}_{}", program_name, sub.cli_name().replace('-', "_"));
        generate_zsh_function(&mut out, sub.args(), &func_name, program_name, false, None);
        generate_zsh_subcommand_helpers(&mut out, sub.args(), &func_name, false);
    }

    // Footer: works for both autoload (fpath) and inline sourcing (eval/source)
    out.push_str(&format!(
        r#"
if [ "$funcstack[1]" = "_{program_name}" ]; then
    _{program_name} "$@"
else
    compdef _{program_name} {program_name}
fi
"#
    ));

    out
}

fn generate_zsh_function(
    out: &mut String,
    args: &ArgLevelSchema,
    func_name: &str,
    _program_name: &str,
    include_shape: bool,
    extra_subcommand: Option<&Subcommand>,
) {
    out.push_str(&format!(
        r#"_{func_name}() {{
    local -a options
    local -a commands
    local ret=1

"#
    ));

    let (flags, subcommands) = collect_options(args, include_shape, extra_subcommand);

    // Build options array with proper zsh _arguments format
    out.push_str("    options=(\n");
    for flag in &flags {
        let desc = flag.doc.as_deref().unwrap_or("");
        let escaped_desc = escape_zsh_description(desc);

        let choices = format_choices(flag);
        let choice_spec = choices.map(|choices| format!(":value:({})", choices.join(" ")));
        let value_spec = choice_spec.as_deref().unwrap_or(match flag.value_mode {
            NamedValueMode::RequiredValue => ":value:_default",
            NamedValueMode::OptionalValue => "::value:_default",
            NamedValueMode::BoolFlag | NamedValueMode::CountedFlag => "",
        });

        let long_names: Vec<&str> = std::iter::once(flag.long.as_str())
            .chain(flag.aliases.iter().map(|alias| alias.as_str()))
            .collect();
        let synonymous = flag
            .short
            .into_iter()
            .map(|short| format!("-{short}"))
            .chain(long_names.iter().map(|long_name| format!("--{long_name}")))
            .collect::<Vec<_>>();
        let exclusion_group = if synonymous.len() > 1 {
            Some(format!("'({})'", synonymous.join(" ")))
        } else {
            None
        };

        if let Some(short) = flag.short {
            if let Some(exclusion_group) = exclusion_group.as_deref() {
                out.push_str(&format!(
                    "        {exclusion_group}-{short}'[{escaped_desc}]{value_spec}'\n",
                ));
            } else {
                out.push_str(&format!("        '-{short}[{escaped_desc}]{value_spec}'\n",));
            }
        }

        for long_name in long_names {
            if let Some(exclusion_group) = exclusion_group.as_deref() {
                out.push_str(&format!(
                    "        {exclusion_group}--{long_name}'[{escaped_desc}]{value_spec}'\n",
                ));
            } else {
                out.push_str(&format!(
                    "        '--{long_name}[{escaped_desc}]{value_spec}'\n",
                ));
            }
        }
    }
    out.push_str("    )\n\n");

    if !subcommands.is_empty() {
        // Build commands array
        out.push_str("    commands=(\n");
        for cmd in &subcommands {
            let desc = cmd.doc.as_deref().unwrap_or("");
            let escaped_desc = escape_zsh_description(desc);
            for name in cmd.all_names() {
                out.push_str(&format!("        '{name}:{escaped_desc}'\n", name = name));
            }
        }
        out.push_str("    )\n\n");

        // Use _arguments with state machine for subcommands
        out.push_str(&format!(
            r#"    _arguments -C \
        $options \
        "1: :->command" \
        "*::arg:->args" \
        && ret=0

    case $state in
        command)
            _describe -t commands '{func_name} commands' commands && ret=0
            ;;
        args)
            case $words[1] in
"#
        ));

        // Add case for each subcommand
        for cmd in &subcommands {
            let sub_func = format!("{}_{}", func_name, cmd.name.replace('-', "_"));
            let case_patterns = cmd.all_names().collect::<Vec<_>>().join("|");
            out.push_str(&format!(
                "                {name})\n                    _{sub_func} && ret=0\n                    ;;\n",
                name = case_patterns,
            ));
        }

        out.push_str(
            r#"            esac
            ;;
    esac

    return ret
}

"#,
        );
    } else {
        // No subcommands, just complete options
        out.push_str(
            r#"    _arguments $options && ret=0
    return ret
}

"#,
        );
    }
}

fn generate_zsh_subcommand_helpers(
    out: &mut String,
    args: &ArgLevelSchema,
    parent_func: &str,
    include_shape: bool,
) {
    for (_, sub) in args.subcommands() {
        let func_name = format!("{}_{}", parent_func, sub.cli_name().replace('-', "_"));
        generate_zsh_function(
            out,
            sub.args(),
            &func_name,
            parent_func,
            include_shape,
            None,
        );
        // Recurse for nested subcommands
        generate_zsh_subcommand_helpers(out, sub.args(), &func_name, include_shape);
    }
}

fn escape_zsh_description(s: &str) -> String {
    s.replace('\'', "'\\''")
        .replace('[', "\\[")
        .replace(']', "\\]")
        .replace(':', "\\:")
}

// === Fish Completion ===

fn generate_fish(
    args: &ArgLevelSchema,
    program_name: &str,
    include_shape: bool,
    builtin_shape_sub: Option<&Subcommand>,
) -> String {
    let mut out = String::new();

    out.push_str(&format!("# Fish completion for {program_name}\n\n"));

    // Generate completions for top level
    generate_fish_level(
        &mut out,
        args,
        program_name,
        &[],
        include_shape,
        builtin_shape_sub,
    );

    // Generate completions for subcommands recursively
    generate_fish_subcommands(&mut out, args, program_name, &[]);
    if let Some(sub) = builtin_shape_sub {
        let sub_path = [sub.cli_name()];
        generate_fish_level(&mut out, sub.args(), program_name, &sub_path, false, None);
        generate_fish_subcommands(&mut out, sub.args(), program_name, &sub_path);
    }

    out
}

fn generate_fish_level(
    out: &mut String,
    args: &ArgLevelSchema,
    program_name: &str,
    path: &[&str],
    include_shape: bool,
    extra_subcommand: Option<&Subcommand>,
) {
    let (flags, subcommands) =
        collect_options(args, include_shape && path.is_empty(), extra_subcommand);

    // Build the condition for this level
    let condition = if path.is_empty() {
        "__fish_use_subcommand".to_string()
    } else {
        // Check that we're in this subcommand context
        let seen_checks: Vec<String> = path
            .iter()
            .map(|cmd| format!("__fish_seen_subcommand_from {cmd}"))
            .collect();
        seen_checks.join("; and ")
    };

    // Add comment for this level
    if !path.is_empty() {
        out.push_str(&format!("\n# {} subcommand\n", path.join(" ")));
    }

    // Add flag completions for this level
    for flag in &flags {
        let desc = flag.doc.as_deref().unwrap_or("");
        out.push_str(&format!("complete -c {program_name}"));

        // Add condition if we're in a subcommand
        if !path.is_empty() {
            out.push_str(&format!(" -n '{condition}'"));
        }

        if let Some(short) = flag.short {
            out.push_str(&format!(" -s {short}"));
        }
        for long_name in std::iter::once(&flag.long).chain(flag.aliases.iter()) {
            out.push_str(&format!(" -l {long_name}"));
        }

        // If flag takes a value, require an argument
        if matches!(
            flag.value_mode,
            NamedValueMode::RequiredValue | NamedValueMode::OptionalValue
        ) {
            out.push_str(" -r");
        }
        if let Some(choices) = format_choices(flag) {
            out.push_str(&format!(" -f -a '{}'", choices.join(" ")));
        }

        if !desc.is_empty() {
            let escaped_desc = desc.replace('\'', "'\\''");
            out.push_str(&format!(" -d '{escaped_desc}'"));
        }
        out.push('\n');
    }

    // Add subcommand completions
    if !subcommands.is_empty() {
        out.push_str(&format!(
            "\n# {prefix}subcommands\n",
            prefix = if path.is_empty() { "" } else { "Nested " }
        ));

        // Build condition that no subcommand of THIS level has been seen yet
        let sub_names: Vec<&str> = subcommands.iter().flat_map(|s| s.all_names()).collect();
        let no_sub_condition = if path.is_empty() {
            "__fish_use_subcommand".to_string()
        } else {
            format!(
                "{}; and not __fish_seen_subcommand_from {}",
                condition,
                sub_names.join(" ")
            )
        };

        for cmd in &subcommands {
            let desc = cmd.doc.as_deref().unwrap_or("");
            let names = cmd.all_names().collect::<Vec<_>>();
            for name in names {
                out.push_str(&format!(
                    "complete -c {program_name} -n '{no_sub_condition}' -f -a {name}"
                ));
                let display_desc = if name == cmd.name {
                    desc.to_string()
                } else {
                    format!("Alias for {}", cmd.name)
                };
                if !display_desc.is_empty() {
                    let escaped_desc = display_desc.replace('\'', "'\\''");
                    out.push_str(&format!(" -d '{escaped_desc}'"));
                }
                out.push('\n');
            }
        }
    }
}

fn generate_fish_subcommands(
    out: &mut String,
    args: &ArgLevelSchema,
    program_name: &str,
    path: &[&str],
) {
    for (_, sub) in args.subcommands() {
        let mut new_path = path.to_vec();
        new_path.push(sub.cli_name());
        generate_fish_level(out, sub.args(), program_name, &new_path, false, None);
        generate_fish_subcommands(out, sub.args(), program_name, &new_path);
    }
}

// === Helper types and functions ===

struct FlagInfo<'a> {
    /// Synthetic flags such as `--shape` have no declared argument.
    arg: Option<&'a ArgSchema>,
    long: String,
    aliases: Vec<String>,
    short: Option<char>,
    doc: Option<String>,
    value_mode: NamedValueMode,
}

#[derive(Clone)]
struct SubcommandInfo {
    name: String,
    aliases: Vec<String>,
    doc: Option<String>,
}

impl SubcommandInfo {
    fn all_names(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.name.as_str()).chain(self.aliases.iter().map(|alias| alias.as_str()))
    }
}

/// Collect flags and subcommands from an ArgLevelSchema.
///
/// This uses the Schema which already has:
/// - Flattened fields at the correct level
/// - Renames applied (effective names)
fn collect_options<'a>(
    args: &'a ArgLevelSchema,
    include_shape: bool,
    extra_subcommand: Option<&Subcommand>,
) -> (Vec<FlagInfo<'a>>, Vec<SubcommandInfo>) {
    let subcommands = args
        .subcommands()
        .values()
        .chain(extra_subcommand)
        .map(subcommand_to_info)
        .collect();
    (collect_flags(args, include_shape), subcommands)
}

fn collect_flags(args: &ArgLevelSchema, include_shape: bool) -> Vec<FlagInfo<'_>> {
    let mut flags = Vec::new();

    // Collect flags from args (Schema already handles flatten)
    for (name, arg) in args.args() {
        if !arg.kind().is_positional() {
            flags.push(arg_to_flag(name, arg));
        }
    }

    if include_shape
        && !flags
            .iter()
            .any(|flag| flag.long == "shape" || flag.aliases.iter().any(|alias| alias == "shape"))
    {
        flags.push(FlagInfo {
            arg: None,
            long: "shape".to_string(),
            aliases: Vec::new(),
            short: None,
            doc: Some("Print the command output shape and exit.".to_string()),
            value_mode: NamedValueMode::BoolFlag,
        });
    }

    flags
}

fn format_choices<'a>(flag: &FlagInfo<'a>) -> Option<&'a [String]> {
    if flag.long != "output-format" && !flag.aliases.iter().any(|name| name == "output-format") {
        return None;
    }
    flag.arg?
        .cli_value_schema()
        .enum_variants()
        .filter(|choices| {
            !choices.is_empty()
                && choices.iter().all(|choice| {
                    !choice.is_empty()
                        && choice.bytes().all(|byte| {
                            byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-'
                        })
                })
        })
}

/// Convert an ArgSchema to FlagInfo.
fn arg_to_flag<'a>(name: &str, arg: &'a ArgSchema) -> FlagInfo<'a> {
    let value_mode = arg
        .named_value_mode()
        .expect("arg_to_flag called on a non-named argument");

    FlagInfo {
        arg: Some(arg),
        long: name.to_kebab_case(),
        aliases: arg.aliases().to_vec(),
        short: arg.kind().short(),
        doc: arg.docs().summary().map(|s| s.trim().to_string()),
        value_mode,
    }
}

/// Convert a Subcommand to SubcommandInfo.
fn subcommand_to_info(sub: &Subcommand) -> SubcommandInfo {
    SubcommandInfo {
        // cli_name is already kebab-case and respects renames
        name: sub.cli_name().to_string(),
        aliases: sub.aliases().to_vec(),
        doc: sub.docs().summary().map(|s| s.trim().to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use facet::Facet;
    use figue_attrs as args;

    #[test]
    fn detects_powershell_executable_names() {
        for path in [
            "pwsh",
            "/usr/bin/pwsh",
            r"C:\Program Files\PowerShell\7\pwsh.EXE",
            r"C:\Windows\System32\WindowsPowerShell\v1.0\PowerShell.exe",
        ] {
            assert!(Shell::is_powershell(path), "{path}");
        }
        for path in ["", "/bin/bash", "notpwsh", "pwsh-wrapper.exe"] {
            assert!(!Shell::is_powershell(path), "{path}");
        }
    }

    /// Common arguments that can be flattened into other structs
    #[derive(Facet)]
    struct CommonArgs {
        /// Enable verbose output
        #[facet(args::named, crate::short = 'v')]
        verbose: bool,

        /// Enable quiet mode
        #[facet(args::named, crate::short = 'q')]
        quiet: bool,
    }

    /// Args struct with flattened common args
    #[derive(Facet)]
    struct ArgsWithFlatten {
        /// Input file
        #[facet(args::positional)]
        input: String,

        /// Common options
        #[facet(flatten)]
        common: CommonArgs,
    }

    #[test]
    fn test_flatten_args_appear_in_completions() {
        let schema = Schema::from_shape(ArgsWithFlatten::SHAPE).unwrap();
        let completions = generate_completions_for_schema(&schema, Shell::Bash, "myapp");

        // Flattened fields should appear at top level
        assert!(
            completions.contains("--verbose"),
            "completions should contain --verbose from flattened CommonArgs"
        );
        assert!(
            completions.contains("-v"),
            "completions should contain -v short flag"
        );
        assert!(
            completions.contains("--quiet"),
            "completions should contain --quiet from flattened CommonArgs"
        );
        assert!(
            completions.contains("-q"),
            "completions should contain -q short flag"
        );

        // The flattened field name 'common' should NOT appear as a flag
        assert!(
            !completions.contains("--common"),
            "completions should not show --common as a flag"
        );
    }

    /// Test struct with a renamed field
    #[derive(Facet)]
    struct ArgsWithRename {
        /// Enable debug mode
        #[facet(args::named, rename = "debug-mode")]
        debug: bool,

        /// Set output file
        #[facet(args::named, rename = "out")]
        output_file: String,
    }

    #[test]
    fn test_rename_respected_in_completions() {
        let schema = Schema::from_shape(ArgsWithRename::SHAPE).unwrap();
        let completions = generate_completions_for_schema(&schema, Shell::Bash, "myapp");

        // Renamed flags should use the renamed name
        assert!(
            completions.contains("--debug-mode"),
            "completions should contain --debug-mode (renamed from debug)"
        );
        assert!(
            completions.contains("--out"),
            "completions should contain --out (renamed from output_file)"
        );

        // Original names should NOT appear
        assert!(
            !completions.contains("--debug ") && !completions.contains("--debug\n"),
            "completions should not show --debug (was renamed to --debug-mode)"
        );
        assert!(
            !completions.contains("--output-file"),
            "completions should not show --output-file (was renamed to --out)"
        );
    }

    /// Subcommand enum with renamed variant
    #[derive(Facet)]
    #[repr(u8)]
    #[allow(dead_code)]
    enum CommandWithRename {
        /// List all items
        List,
        /// Remove an item
        #[facet(rename = "rm")]
        Remove,
    }

    /// Args with subcommand that has a renamed variant
    #[derive(Facet)]
    struct ArgsWithRenamedSubcommand {
        #[facet(args::subcommand)]
        command: Option<CommandWithRename>,
    }

    #[test]
    fn test_subcommand_rename_respected_in_completions() {
        let schema = Schema::from_shape(ArgsWithRenamedSubcommand::SHAPE).unwrap();
        let completions = generate_completions_for_schema(&schema, Shell::Bash, "myapp");

        // Should use the CLI name (kebab-case of effective name)
        // Bash format is: commands="list rm"
        assert!(
            completions.contains("list"),
            "completions should contain 'list' subcommand"
        );
        assert!(
            completions.contains("rm"),
            "completions should contain 'rm' subcommand (renamed from Remove)"
        );

        // Original name 'remove' should NOT appear (was renamed to 'rm')
        // We need to be careful: "remove" should not appear as a standalone subcommand
        assert!(
            !completions.contains("remove"),
            "completions should not show 'remove' (was renamed to 'rm')"
        );
    }

    #[test]
    fn test_zsh_completions_with_docs() {
        let schema = Schema::from_shape(ArgsWithFlatten::SHAPE).unwrap();
        let completions = generate_completions_for_schema(&schema, Shell::Zsh, "myapp");

        // Doc comments should appear in zsh completions
        assert!(
            completions.contains("verbose output"),
            "zsh completions should include doc for --verbose"
        );
        assert!(
            completions.contains("quiet mode"),
            "zsh completions should include doc for --quiet"
        );
    }

    #[test]
    fn test_fish_completions_with_docs() {
        let schema = Schema::from_shape(ArgsWithFlatten::SHAPE).unwrap();
        let completions = generate_completions_for_schema(&schema, Shell::Fish, "myapp");

        // Doc comments should appear in fish completions
        assert!(
            completions.contains("verbose output"),
            "fish completions should include doc for --verbose"
        );
        assert!(
            completions.contains("quiet mode"),
            "fish completions should include doc for --quiet"
        );
    }

    /// Git-like CLI with nested subcommands for testing
    #[derive(Facet)]
    #[allow(dead_code)]
    struct GitLikeArgs {
        /// Show version information
        #[facet(args::named)]
        version: bool,

        /// Git command to run
        #[facet(args::subcommand)]
        command: Option<GitCommand>,
    }

    #[derive(Facet)]
    #[repr(u8)]
    #[allow(dead_code)]
    enum GitCommand {
        /// Clone a repository
        Clone {
            /// The repository URL to clone
            #[facet(args::positional)]
            url: String,

            /// Clone only the specified branch
            #[facet(default, args::named, args::short = 'b')]
            branch: Option<String>,
        },
        /// Manage remotes
        Remote {
            /// Remote action to perform
            #[facet(args::subcommand)]
            action: RemoteAction,
        },
    }

    #[derive(Facet)]
    #[repr(u8)]
    #[allow(dead_code)]
    enum RemoteAction {
        /// Add a remote
        Add {
            /// Name of the remote
            #[facet(args::positional)]
            name: String,
        },
        /// Remove a remote
        #[facet(rename = "rm")]
        Remove {
            /// Name of the remote
            #[facet(args::positional)]
            name: String,
        },
    }

    #[test]
    fn test_zsh_inline_sourcing_format() {
        let schema = Schema::from_shape(ArgsWithFlatten::SHAPE).unwrap();
        let completions = generate_completions_for_schema(&schema, Shell::Zsh, "myapp");

        // Should have the inline-compatible footer
        assert!(
            completions.contains("compdef _myapp myapp"),
            "zsh completions should have compdef for inline sourcing"
        );
        assert!(
            completions.contains(r#"if [ "$funcstack[1]" = "_myapp" ]"#),
            "zsh completions should detect autoload vs inline sourcing"
        );
    }

    #[test]
    fn test_nested_subcommands_zsh() {
        let schema = Schema::from_shape(GitLikeArgs::SHAPE).unwrap();
        let completions = generate_completions_for_schema(&schema, Shell::Zsh, "git");

        // Should have top-level subcommands
        assert!(
            completions.contains("'clone:"),
            "zsh completions should have clone subcommand"
        );
        assert!(
            completions.contains("'remote:"),
            "zsh completions should have remote subcommand"
        );

        // Should have nested subcommand function for 'remote'
        assert!(
            completions.contains("_git_remote()"),
            "zsh completions should generate function for remote subcommand"
        );

        // Should have nested subcommand 'rm' (renamed from Remove)
        assert!(
            completions.contains("'rm:"),
            "zsh completions should have 'rm' subcommand (renamed from Remove)"
        );
    }

    #[test]
    fn test_nested_subcommands_bash() {
        let schema = Schema::from_shape(GitLikeArgs::SHAPE).unwrap();
        let completions = generate_completions_for_schema(&schema, Shell::Bash, "git");

        // Should have top-level subcommand handling
        assert!(
            completions.contains("clone"),
            "bash completions should have clone subcommand"
        );
        assert!(
            completions.contains("remote"),
            "bash completions should have remote subcommand"
        );

        // Should generate subcommand completion functions
        assert!(
            completions.contains("_git_remote()"),
            "bash completions should generate function for remote subcommand"
        );

        // Nested subcommand 'rm' should appear
        assert!(
            completions.contains("rm"),
            "bash completions should have 'rm' subcommand"
        );
    }

    #[test]
    fn test_nested_subcommands_fish() {
        let schema = Schema::from_shape(GitLikeArgs::SHAPE).unwrap();
        let completions = generate_completions_for_schema(&schema, Shell::Fish, "git");

        // Should have top-level subcommands
        assert!(
            completions.contains("-a clone"),
            "fish completions should have clone subcommand"
        );
        assert!(
            completions.contains("-a remote"),
            "fish completions should have remote subcommand"
        );

        // Should have nested subcommand handling
        assert!(
            completions.contains("__fish_seen_subcommand_from remote"),
            "fish completions should handle remote subcommand context"
        );

        // Nested 'rm' subcommand
        assert!(
            completions.contains("-a rm"),
            "fish completions should have 'rm' subcommand"
        );
    }

    #[test]
    fn test_value_flags_distinguished_from_bool_flags() {
        let schema = Schema::from_shape(ArgsWithRename::SHAPE).unwrap();
        let completions = generate_completions_for_schema(&schema, Shell::Zsh, "myapp");

        // Bool flag (debug-mode) should NOT have :value:_default
        // The debug field is bool
        assert!(
            !completions.contains("--debug-mode[Enable debug mode]:value"),
            "bool flag should not require value"
        );

        // String flag (out) SHOULD have :value:_default
        assert!(
            completions.contains("--out[Set output file]:value:_default"),
            "string flag should require value"
        );
    }
    #[derive(Facet)]
    struct ArgsWithAlias {
        #[facet(args::named, args::alias = "colour")]
        color: bool,
    }

    #[derive(Facet)]
    struct ArgsWithShortAlias {
        #[facet(args::named, args::short = 'c', args::alias = "colour")]
        color: bool,
    }

    #[derive(Facet)]
    #[repr(u8)]
    enum CommandWithAlias {
        #[facet(args::alias = "profiles")]
        Profile,
    }

    #[derive(Facet)]
    struct ArgsWithAliasedSubcommand {
        #[facet(args::subcommand)]
        command: Option<CommandWithAlias>,
    }

    #[test]
    fn test_aliases_appear_in_bash_completions() {
        let schema = Schema::from_shape(ArgsWithAlias::SHAPE).unwrap();
        let completions = generate_completions_for_schema(&schema, Shell::Bash, "myapp");
        assert!(
            completions.contains("--colour"),
            "expected alias in bash completions: {completions}"
        );
    }

    #[test]
    fn test_aliases_appear_in_fish_completions() {
        let schema = Schema::from_shape(ArgsWithAlias::SHAPE).unwrap();
        let completions = generate_completions_for_schema(&schema, Shell::Fish, "myapp");
        assert!(
            completions.contains(" -l colour"),
            "expected alias in fish completions: {completions}"
        );
    }

    #[test]
    fn test_aliases_share_one_zsh_exclusion_group() {
        let schema = Schema::from_shape(ArgsWithShortAlias::SHAPE).unwrap();
        let completions = generate_completions_for_schema(&schema, Shell::Zsh, "myapp");
        let group = "'(-c --color --colour)'";

        assert!(
            completions.contains(&format!("{group}-c")),
            "expected short flag to use shared exclusion group: {completions}"
        );
        assert!(
            completions.contains(&format!("{group}--color")),
            "expected canonical long flag to use shared exclusion group: {completions}"
        );
        assert!(
            completions.contains(&format!("{group}--colour")),
            "expected alias long flag to use shared exclusion group: {completions}"
        );
    }

    #[test]
    fn test_subcommand_aliases_appear_in_completions() {
        let schema = Schema::from_shape(ArgsWithAliasedSubcommand::SHAPE).unwrap();
        let bash = generate_completions_for_schema(&schema, Shell::Bash, "myapp");
        let fish = generate_completions_for_schema(&schema, Shell::Fish, "myapp");
        assert!(
            bash.contains("profiles"),
            "expected subcommand alias in bash completions: {bash}"
        );
        assert!(
            fish.contains("profiles"),
            "expected subcommand alias in fish completions: {fish}"
        );
    }
}
