use crate::assert_help_snapshot;
use facet::Facet;
use figue as args;
use figue::FigueBuiltins;

/// A sample CLI application for testing help generation.
///
/// This is a longer description that spans multiple lines
/// to test how doc comments are handled.
#[derive(Facet, Debug)]
struct SimpleArgs {
    /// Enable verbose output
    #[facet(args::named, args::short = 'v')]
    verbose: bool,

    /// Number of parallel jobs
    #[facet(args::named, args::short = 'j', args::label = "count")]
    jobs: Option<usize>,

    /// Input file to process
    #[facet(args::positional)]
    input: String,

    /// Output file (optional)
    #[facet(default, args::positional)]
    output: Option<String>,

    /// Standard CLI options
    #[facet(flatten)]
    builtins: FigueBuiltins,
}

#[test]
fn test_help_simple_struct() {
    let config = figue::HelpConfig {
        program_name: Some("myapp".to_string()),
        version: Some("1.0.0".to_string()),
        ..Default::default()
    };
    let help = figue::generate_help::<SimpleArgs>(&config);
    assert_help_snapshot!(help);
}

/// Git-like CLI with subcommands
#[derive(Facet, Debug)]
struct GitArgs {
    /// Git command to run
    #[facet(args::subcommand)]
    command: GitCommand,

    /// Standard CLI options
    #[facet(flatten)]
    builtins: FigueBuiltins,
}

/// Available git commands
#[derive(Facet, Debug)]
#[repr(u8)]
#[allow(dead_code)]
enum GitCommand {
    /// Clone a repository
    Clone {
        /// URL of the repository to clone
        #[facet(args::positional)]
        url: String,
        /// Directory to clone into
        #[facet(default, args::positional)]
        directory: Option<String>,
    },
    /// Show commit history
    Log {
        /// Number of commits to show
        #[facet(args::named, args::short = 'n')]
        count: Option<usize>,
        /// Show one line per commit
        #[facet(args::named)]
        oneline: bool,
    },
    /// Manage remotes
    Remote {
        /// Remote subcommand
        #[facet(args::subcommand)]
        action: RemoteAction,
    },
}

/// Remote management commands
#[derive(Facet, Debug)]
#[repr(u8)]
#[allow(dead_code)]
enum RemoteAction {
    /// Add a new remote
    Add {
        /// Name of the remote
        #[facet(args::positional)]
        name: String,
        /// URL of the remote
        #[facet(args::positional)]
        url: String,
    },
    /// Remove a remote
    #[facet(rename = "rm")]
    Remove {
        /// Name of the remote to remove
        #[facet(args::positional)]
        name: String,
    },
    /// List all remotes
    #[facet(rename = "ls")]
    List {
        /// Show verbose output
        #[facet(args::named, args::short = 'v')]
        verbose: bool,
    },
}

#[test]
fn test_help_with_subcommands() {
    let config = figue::HelpConfig {
        program_name: Some("git".to_string()),
        version: Some("2.40.0".to_string()),
        ..Default::default()
    };
    let help = figue::generate_help::<GitArgs>(&config);
    assert_help_snapshot!(help);
}

#[test]
fn test_help_enum_only() {
    let config = figue::HelpConfig {
        program_name: Some("git".to_string()),
        ..Default::default()
    };
    let help = figue::generate_help::<GitCommand>(&config);
    assert_help_snapshot!(help);
}

/// Test that --help and -h flags trigger help when FigueBuiltins is present
#[test]
fn test_help_flags() {
    // --help
    let result = figue::from_slice::<SimpleArgs>(&["--help"]);
    assert!(result.is_err());
    let err = result.unwrap_err();
    assert!(err.is_help());
    assert!(err.help_text().is_some());
    // -h
    let result = figue::from_slice::<SimpleArgs>(&["-h"]);
    assert!(result.is_err());
    let err = result.unwrap_err();
    assert!(err.is_help());
}

#[test]
fn test_html_help_flag_writes_html_file() {
    let result = figue::from_slice::<SimpleArgs>(&["--html-help"]).into_result();

    let Err(figue::DriverError::HtmlHelp { path }) = result else {
        panic!("expected HTML help request");
    };

    assert_eq!(
        path.file_name().and_then(|name| name.to_str()),
        Some("index.html")
    );

    let html = std::fs::read_to_string(&path).expect("HTML help file should be readable");
    assert!(html.contains("<!doctype html>"));
    assert!(html.contains("A sample CLI application for testing help generation."));
    assert!(html.contains("--html-help"));
    assert!(html.contains("&lt;INPUT&gt;"));
}

/// Test that help output for tuple variant subcommands shows flattened fields
/// instead of `--0 <STRUCTNAME>`.
#[test]
fn test_tuple_variant_subcommand_help_flattening() {
    #[derive(Facet, Debug)]
    struct BuildArgs {
        /// Build in release mode
        #[facet(args::named, args::short = 'r')]
        release: bool,

        /// Disable spawning processes
        #[facet(args::named)]
        no_spawn: bool,

        /// Disable TUI mode
        #[facet(args::named)]
        no_tui: bool,
    }

    #[derive(Facet, Debug)]
    #[repr(u8)]
    #[allow(dead_code)]
    enum Command {
        /// Build the project
        Build(BuildArgs),
        /// Run tests
        Test {
            /// Run in verbose mode
            #[facet(args::named, args::short = 'v')]
            verbose: bool,
        },
    }

    #[derive(Facet, Debug)]
    struct Args {
        #[facet(args::subcommand)]
        command: Command,

        #[facet(flatten)]
        builtins: FigueBuiltins,
    }

    // Test help for the main command
    let config = figue::HelpConfig {
        program_name: Some("myapp".to_string()),
        ..Default::default()
    };
    let help = figue::generate_help::<Args>(&config);
    assert_help_snapshot!("tuple_variant_main_help", help);
}

// ------------------------------------------------------------------------
// Subcommand-aware help generation
// ------------------------------------------------------------------------
// When a user runs `myapp subcommand --help`, the help output should be
// tailored to that specific subcommand, not the root help.

/// CLI with subcommands for testing subcommand-specific help
#[derive(Facet, Debug)]
struct PkgManager {
    /// Package manager command
    #[facet(args::subcommand)]
    command: PkgCommand,

    /// Standard CLI options
    #[facet(flatten)]
    builtins: FigueBuiltins,
}

#[derive(Facet, Debug)]
#[repr(u8)]
#[allow(dead_code)]
enum PkgCommand {
    /// Install a package
    Install {
        /// Package name to install
        #[facet(args::positional)]
        package: String,

        /// Install globally
        #[facet(args::named, args::short = 'g')]
        global: bool,

        /// Force reinstall even if already installed
        #[facet(args::named, args::short = 'f')]
        force: bool,
    },
    /// Remove a package
    #[facet(rename = "rm")]
    Remove {
        /// Package name to remove
        #[facet(args::positional)]
        package: String,

        /// Don't ask for confirmation
        #[facet(args::named, args::short = 'y')]
        yes: bool,
    },
    /// List installed packages
    #[facet(rename = "ls")]
    List {
        /// Show all versions
        #[facet(args::named, args::short = 'a')]
        all: bool,

        /// Output as JSON
        #[facet(args::named)]
        json: bool,
    },
}

#[test]

fn test_help_subcommand_install() {
    // `pkg install --help` should show help specific to the install subcommand
    let result = figue::from_slice::<PkgManager>(&["install", "--help"]);
    assert!(result.is_err());
    let err = result.unwrap_err();
    assert!(err.is_help(), "expected help error, got: {:?}", err);

    let help = err.help_text().expect("should have help text");
    assert_help_snapshot!("subcommand_install_help", help);
}

#[test]

fn test_help_subcommand_remove() {
    // `pkg rm --help` should show help specific to the remove subcommand
    let result = figue::from_slice::<PkgManager>(&["rm", "--help"]);
    assert!(result.is_err());
    let err = result.unwrap_err();
    assert!(err.is_help(), "expected help error, got: {:?}", err);
    let help = err.help_text().expect("should have help text");
    assert_help_snapshot!("subcommand_remove_help", help);
}

#[test]
fn test_help_implementation_source_disabled_by_default() {
    let result = figue::from_slice::<PkgManager>(&["--help"]);
    assert!(result.is_err());
    let err = result.unwrap_err();
    assert!(err.is_help(), "expected help error, got: {:?}", err);

    let help = err.help_text().expect("should have help text");
    assert!(
        !help.contains("Implementation:"),
        "default help output should not include implementation section"
    );
}

#[test]
fn test_help_implementation_source_included_when_enabled() {
    let config = figue::builder::<PkgManager>()
        .expect("schema should be valid")
        .cli(|cli| cli.args(["--help"]))
        .help(|h| h.include_implementation_source_file(true))
        .build();

    let result = figue::Driver::new(config).run().into_result();
    assert!(result.is_err());
    let err = result.unwrap_err();
    assert!(err.is_help(), "expected help error, got: {:?}", err);

    let help = err.help_text().expect("should have help text");
    assert!(
        help.contains("Implementation:"),
        "help output should include implementation section when enabled"
    );
    assert!(
        help.contains("help.rs"),
        "implementation section should point to source file"
    );
}

#[test]
fn test_subcommand_help_implementation_source_included_when_enabled() {
    let config = figue::builder::<PkgManager>()
        .expect("schema should be valid")
        .cli(|cli| cli.args(["install", "--help"]))
        .help(|h| h.include_implementation_source_file(true))
        .build();

    let result = figue::Driver::new(config).run().into_result();
    assert!(result.is_err());
    let err = result.unwrap_err();
    assert!(err.is_help(), "expected help error, got: {:?}", err);

    let help = err.help_text().expect("should have help text");
    assert!(
        help.contains("install"),
        "help should be install subcommand help"
    );
    assert!(
        help.contains("Implementation:"),
        "subcommand help should include implementation section when enabled"
    );
}

#[test]
fn test_help_implementation_url_included_when_enabled() {
    let config = figue::builder::<PkgManager>()
        .expect("schema should be valid")
        .cli(|cli| cli.args(["--help"]))
        .help(|h| {
            h.include_implementation_url(|path| {
                format!(
                    "https://example.com/repo/blob/main/{}",
                    path.replace('\\', "/")
                )
            })
        })
        .build();

    let result = figue::Driver::new(config).run().into_result();
    assert!(result.is_err());
    let err = result.unwrap_err();
    assert!(err.is_help(), "expected help error, got: {:?}", err);

    let help = err.help_text().expect("should have help text");
    assert!(
        help.contains("Implementation:"),
        "help output should include implementation section when URL is enabled"
    );
    assert!(
        help.contains("https://example.com/repo/blob/main/"),
        "help output should include implementation URL"
    );
}

#[test]
fn test_help_implementation_source_and_git_url_both_included() {
    let config = figue::builder::<PkgManager>()
        .expect("schema should be valid")
        .cli(|cli| cli.args(["--help"]))
        .help(|h| {
            h.include_implementation_source_file(true)
                .include_implementation_git_url(
                    "TeamDman/teamy-rust-cli",
                    "56fe5d44a726bb2e44bd7c338103377aa02feedc",
                )
        })
        .build();

    let result = figue::Driver::new(config).run().into_result();
    assert!(result.is_err());
    let err = result.unwrap_err();
    assert!(err.is_help(), "expected help error, got: {:?}", err);

    let help = err.help_text().expect("should have help text");
    assert!(
        help.contains("Implementation:"),
        "help output should include implementation section"
    );
    assert!(
        help.contains("help.rs"),
        "help output should include implementation source file path"
    );
    assert!(
        help.contains("https://github.com/TeamDman/teamy-rust-cli/blob/56fe5d44a726bb2e44bd7c338103377aa02feedc/"),
        "help output should include generated GitHub implementation URL"
    );
}

#[test]

fn test_help_subcommand_list() {
    // `pkg ls --help` should show help specific to the list subcommand
    let result = figue::from_slice::<PkgManager>(&["ls", "--help"]);
    assert!(result.is_err());
    let err = result.unwrap_err();
    assert!(err.is_help(), "expected help error, got: {:?}", err);

    let help = err.help_text().expect("should have help text");
    assert_help_snapshot!("subcommand_list_help", help);
}

#[test]
fn test_help_root_shows_all_subcommands() {
    // `pkg --help` should show the root help with all subcommands listed
    let result = figue::from_slice::<PkgManager>(&["--help"]);
    assert!(result.is_err());
    let err = result.unwrap_err();
    assert!(err.is_help(), "expected help error, got: {:?}", err);

    let help = err.help_text().expect("should have help text");
    assert_help_snapshot!("subcommand_root_help", help);
}

#[test]
fn test_html_help_after_subcommand_still_writes_root_document() {
    // `pkg install --html-help` should write the full app-wide HTML document,
    // not a document scoped only to the already-parsed `install` subcommand.
    let result = figue::from_slice::<PkgManager>(&["install", "--html-help"]).into_result();

    let Err(figue::DriverError::HtmlHelp { path }) = result else {
        panic!("expected HTML help request");
    };

    let html = std::fs::read_to_string(&path).expect("HTML help file should be readable");
    assert!(html.contains("<!doctype html>"));
    assert!(html.contains("CLI with subcommands for testing subcommand-specific help"));
    assert!(html.contains("Install a package"));
    assert!(html.contains("Remove a package"));
    assert!(html.contains("List installed packages"));
    assert!(html.contains("--html-help"));
    assert!(html.contains("id=\"command-install\""));
    assert!(html.contains("window.FIGUE_INITIAL_ANCHOR = \"command-install\""));
}

#[test]
fn test_help_list_short_root_shows_immediate_subcommands() {
    let result = figue::from_slice::<PkgManager>(&["help", "list", "--short"]);
    assert!(result.is_err());
    let err = result.unwrap_err();
    assert!(err.is_help(), "expected help error, got: {:?}", err);

    let help = err.help_text().expect("should have help text");
    assert!(
        help.contains("install"),
        "short list should include install"
    );
    assert!(help.contains("rm"), "short list should include rm");
    assert!(help.contains("ls"), "short list should include ls");
    assert!(
        !help.contains("--global"),
        "short list should not include flag details"
    );
}

#[test]
fn test_help_list_root_shows_subcommand_helps() {
    let result = figue::from_slice::<PkgManager>(&["help", "list"]);
    assert!(result.is_err());
    let err = result.unwrap_err();
    assert!(err.is_help(), "expected help error, got: {:?}", err);

    let help = err.help_text().expect("should have help text");
    assert!(
        help.contains("install"),
        "full list should include install help"
    );
    assert!(
        help.contains("--[no-]global"),
        "full list should include install flags"
    );
    assert!(help.contains("rm"), "full list should include rm help");
    assert!(
        help.contains("--[no-]yes"),
        "full list should include rm flags"
    );
    assert!(help.contains("ls"), "full list should include ls help");
    assert!(
        help.contains("--[no-]json"),
        "full list should include ls flags"
    );
}

// Nested subcommands: help should be aware of the full path
#[derive(Facet, Debug)]
struct NestedCli {
    #[facet(args::subcommand)]
    command: TopLevel,

    #[facet(flatten)]
    builtins: FigueBuiltins,
}

#[derive(Facet, Debug)]
#[repr(u8)]
#[allow(dead_code)]
enum TopLevel {
    /// Manage repositories
    Repo {
        #[facet(args::subcommand)]
        action: RepoCmd,
    },
    /// Show version
    Version,
}

#[derive(Facet, Debug)]
#[repr(u8)]
#[allow(dead_code)]
enum RepoCmd {
    /// Clone a repository
    Clone {
        /// Repository URL
        #[facet(args::positional)]
        url: String,

        /// Clone depth (shallow clone)
        #[facet(args::named)]
        depth: Option<u32>,

        /// Branch to clone
        #[facet(args::named, args::short = 'b')]
        branch: Option<String>,
    },
    /// Push changes
    Push {
        /// Remote name
        #[facet(args::positional, default)]
        remote: Option<String>,

        /// Force push
        #[facet(args::named, args::short = 'f')]
        force: bool,
    },
}

#[test]

fn test_help_nested_subcommand_clone() {
    // `myapp repo clone --help` should show clone-specific help
    let result = figue::from_slice::<NestedCli>(&["repo", "clone", "--help"]);
    assert!(result.is_err());
    let err = result.unwrap_err();
    assert!(err.is_help(), "expected help error, got: {:?}", err);

    let help = err.help_text().expect("should have help text");
    assert_help_snapshot!("nested_subcommand_clone_help", help);
}

#[test]

fn test_help_nested_subcommand_push() {
    // `myapp repo push --help` should show push-specific help
    let result = figue::from_slice::<NestedCli>(&["repo", "push", "--help"]);
    assert!(result.is_err());
    let err = result.unwrap_err();
    assert!(err.is_help(), "expected help error, got: {:?}", err);

    let help = err.help_text().expect("should have help text");
    assert_help_snapshot!("nested_subcommand_push_help", help);
}

#[test]

fn test_help_nested_intermediate_level() {
    // `myapp repo --help` should show repo-level help (listing clone, push)
    let result = figue::from_slice::<NestedCli>(&["repo", "--help"]);
    assert!(result.is_err());
    let err = result.unwrap_err();
    assert!(err.is_help(), "expected help error, got: {:?}", err);

    let help = err.help_text().expect("should have help text");
    assert_help_snapshot!("nested_intermediate_repo_help", help);
}

#[test]
fn test_help_list_short_nested_shows_immediate_subcommands() {
    let result = figue::from_slice::<NestedCli>(&["repo", "help", "list", "--short"]);
    assert!(result.is_err());
    let err = result.unwrap_err();
    assert!(err.is_help(), "expected help error, got: {:?}", err);

    let help = err.help_text().expect("should have help text");
    assert!(
        help.contains("clone"),
        "nested short list should include clone"
    );
    assert!(
        help.contains("push"),
        "nested short list should include push"
    );
    assert!(
        !help.contains("--force"),
        "nested short list should not include flag details"
    );
}

#[test]

fn test_help_short_flag_h_works_in_subcommand() {
    // `pkg install -h` should also work
    let result = figue::from_slice::<PkgManager>(&["install", "-h"]);
    assert!(result.is_err());
    let err = result.unwrap_err();
    assert!(
        err.is_help(),
        "expected help error for -h flag, got: {:?}",
        err
    );
}

#[test]
fn test_help_shows_subcommand_aliases_with_canonical_name() {
    #[derive(Facet, Debug)]
    struct Cli {
        #[facet(args::subcommand)]
        command: Command,

        #[facet(flatten)]
        builtins: args::FigueBuiltins,
    }

    #[derive(Facet, Debug)]
    #[repr(u8)]
    #[allow(dead_code)]
    enum Command {
        #[facet(args::alias = "profiles")]
        Profile,
    }

    let result = figue::from_slice::<Cli>(&["--help"]);
    assert!(result.is_err());
    let err = result.unwrap_err();
    assert!(err.is_help(), "expected help error, got: {:?}", err);

    let help = err.help_text().expect("should have help text");
    assert!(help.contains("profile"), "help should show canonical subcommand: {help}");
    assert!(help.contains("aliases: profiles"), "help should surface compatibility aliases: {help}");
}

#[derive(Facet, Debug)]
#[repr(u8)]
#[allow(dead_code)]
enum AppDir {
    Local,
    Roaming,
    Common,
    SavedGames,
    Temp,
    Cache,
}

const APP_DIR_VARIANTS: &[&str] = &["local", "roaming", "common", "saved-games", "temp", "cache"];

fn assert_lists_app_dir_variants(help: &str) {
    let plain = crate::common::strip_ansi(help);
    for variant in APP_DIR_VARIANTS {
        assert!(
            help.contains(variant),
            "raw help should list {variant}: {help}"
        );
        assert!(
            plain.contains(variant),
            "ANSI-stripped help should list {variant}: {plain}"
        );
    }
    assert!(
        plain.contains("[possible values: "),
        "help should label the accepted values: {plain}"
    );
}

#[test]
fn test_help_required_positional_enum_lists_variants() {
    #[derive(Facet, Debug)]
    struct Args {
        /// Application data directory.
        #[facet(args::positional)]
        dir: AppDir,
    }

    let help = figue::generate_help::<Args>(&figue::HelpConfig {
        program_name: Some("app".to_string()),
        ..Default::default()
    });
    let plain = crate::common::strip_ansi(&help);

    assert!(plain.contains("app <DIR>"), "{plain}");
    assert!(plain.contains("<DIR> [Required]"), "{plain}");
    assert_lists_app_dir_variants(&help);
}

#[test]
fn test_help_defaulted_positional_enum_shows_default_and_variants() {
    #[derive(Facet, Debug)]
    struct Args {
        /// Application data directory.
        #[facet(args::positional, default = AppDir::Roaming)]
        dir: AppDir,
    }

    let help = figue::generate_help::<Args>(&figue::HelpConfig {
        program_name: Some("app".to_string()),
        ..Default::default()
    });
    let plain = crate::common::strip_ansi(&help);

    assert!(plain.contains("app [DIR]"), "{plain}");
    assert!(plain.contains("<DIR> [Default: `Roaming`]"), "{plain}");
    assert_lists_app_dir_variants(&help);
}

#[test]
fn test_help_optional_positional_enum_lists_variants() {
    #[derive(Facet, Debug)]
    struct Args {
        /// Application data directory.
        #[facet(default, args::positional)]
        dir: Option<AppDir>,
    }

    let help = figue::generate_help::<Args>(&figue::HelpConfig {
        program_name: Some("app".to_string()),
        ..Default::default()
    });
    let plain = crate::common::strip_ansi(&help);

    assert!(plain.contains("app [DIR]"), "{plain}");
    assert!(!plain.contains("[Required]"), "{plain}");
    assert_lists_app_dir_variants(&help);
}
