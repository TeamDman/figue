use std::collections::HashMap;
use std::sync::Arc;

use facet::Facet;
use facet_core::Shape;
use figue::{Driver, DriverError, FigueBuiltins, builder, generate_shape_description};

// ============================================================================
// Sample Output Types
// ============================================================================

#[derive(Clone, Facet)]
#[facet(transparent)]
struct ResourceId(String);

#[derive(Clone, Facet)]
struct TagDetail {
    source: String,
    verified: bool,
}

#[derive(Clone, Facet)]
struct Owner {
    email: String,
    tag: TagDetail,
}

#[derive(Clone, Facet)]
#[repr(u8)]
#[allow(dead_code)]
enum ProvisioningState {
    Succeeded,
    Failed { message: String },
    Redirect(ResourceId),
}

#[derive(Clone, Facet)]
struct ResourceRecord {
    id: ResourceId,
    name: String,
    state: ProvisioningState,
    owner: Option<Arc<Owner>>,
    labels: HashMap<String, String>,
}

#[derive(Clone, Facet)]
struct RecursiveNode {
    name: String,
    #[facet(recursive_type)]
    next: Option<Box<RecursiveNode>>,
    #[facet(recursive_type)]
    children: Vec<RecursiveNode>,
}

#[derive(Clone, Facet)]
struct GroupSummary {
    group_name: String,
    count: usize,
}

// ============================================================================
// Single-Command CLI
// ============================================================================

#[derive(Debug, Facet)]
struct SingleCmdArgs {
    /// Target identifier
    #[facet(figue::named)]
    id: String,

    /// Optional positional filter
    #[facet(figue::positional, default)]
    filter: Option<String>,

    #[facet(flatten)]
    builtins: FigueBuiltins,
}

#[derive(Debug, Facet)]
struct WrappedEnvelope<T> {
    #[facet(flatten)]
    inner: T,
    #[facet(flatten)]
    builtins: FigueBuiltins,
}

#[derive(Debug, Facet)]
struct InnerSingleCmd {
    #[facet(figue::named)]
    id: String,
}

// ============================================================================
// Nested Subcommand CLI (groups, aliases, required args, runtime mounts)
// ============================================================================

#[derive(Debug, Facet)]
struct NestedCli {
    #[facet(flatten)]
    builtins: FigueBuiltins,

    #[facet(figue::named, default)]
    verbose: bool,

    #[facet(figue::subcommand)]
    command: Option<RootCommand>,
}

#[derive(Debug, Facet)]
#[repr(u8)]
#[allow(dead_code)]
enum RootCommand {
    /// Manage users.
    #[facet(figue::alias = "u")]
    User(UserGroupArgs),

    /// Manage recursive trees.
    Tree(TreeArgs),

    /// Print status without a declared output shape.
    Status,
}

#[derive(Debug, Facet)]
struct UserGroupArgs {
    #[facet(figue::subcommand)]
    command: UserCommand,
}

#[derive(Debug, Facet)]
#[repr(u8)]
#[allow(dead_code)]
enum UserCommand {
    /// List users.
    #[facet(figue::alias = "ls")]
    List(UserListArgs),

    /// Show one user.
    #[facet(figue::alias = "s")]
    Show(UserShowArgs),
}

#[derive(Debug, Facet)]
struct UserListArgs {
    #[facet(figue::named)]
    tenant: String,
}

#[derive(Debug, Facet)]
struct UserShowArgs {
    /// Required user ID.
    #[facet(figue::named)]
    id: String,

    /// Optional output format.
    #[facet(figue::named, default)]
    format: Option<String>,
}

#[derive(Debug, Facet)]
struct TreeArgs {
    #[facet(figue::named)]
    root: String,
}

// Runtime-mounted command with nested subcommand
#[derive(Debug, Facet)]
struct MountedInventoryArgs {
    #[facet(figue::subcommand, default)]
    command: Option<MountedInventoryCommand>,
}

#[derive(Debug, Facet)]
#[repr(u8)]
#[allow(dead_code)]
enum MountedInventoryCommand {
    /// Inspect mounted inventory records.
    Inspect(MountedInspectArgs),
}

#[derive(Debug, Facet)]
struct MountedInspectArgs {
    #[facet(figue::named)]
    region: String,
}

fn nested_resolver(command_shape: &'static Shape) -> Option<&'static Shape> {
    if command_shape.is_shape(UserListArgs::SHAPE) {
        Some(<Vec<ResourceRecord>>::SHAPE)
    } else if command_shape.is_shape(UserShowArgs::SHAPE) {
        Some(ResourceRecord::SHAPE)
    } else if command_shape.is_shape(TreeArgs::SHAPE) {
        Some(RecursiveNode::SHAPE)
    } else if command_shape.is_shape(MountedInventoryArgs::SHAPE) {
        Some(GroupSummary::SHAPE)
    } else if command_shape.is_shape(MountedInspectArgs::SHAPE) {
        Some(Owner::SHAPE)
    } else {
        None
    }
}

fn strip(text: &str) -> String {
    strip_ansi_escapes::strip_str(text)
}

// ============================================================================
// Tests: Default CLI without .shape(...)
// ============================================================================

#[test]
fn default_cli_without_shape_rejects_flag_and_omits_from_help_and_completions() {
    let config = builder::<SingleCmdArgs>()
        .unwrap()
        .cli(|cli| cli.args(["--shape"]).strict())
        .help(|h| h.program_name("demo"))
        .build();
    let err = Driver::new(config).run().unwrap_err();
    assert!(
        matches!(err, DriverError::Failed { .. }),
        "expected unknown flag failure without .shape(...), got: {err:?}"
    );
    assert!(err.to_string().contains("unknown flag: --shape"));

    let help_config = builder::<SingleCmdArgs>()
        .unwrap()
        .cli(|cli| cli.args(["--help"]))
        .help(|h| h.program_name("demo"))
        .build();
    let Err(DriverError::Help { text, .. }) = Driver::new(help_config).run().into_result() else {
        panic!("expected help");
    };
    assert!(
        !text.contains("--shape"),
        "help must omit --shape when not configured: {text}"
    );

    for shell in ["bash", "zsh", "fish", "powershell", "pwsh"] {
        let comp_config = builder::<SingleCmdArgs>()
            .unwrap()
            .cli(|cli| cli.args(["--completions", shell]))
            .help(|h| h.program_name("demo"))
            .build();
        let Err(DriverError::Completions { script }) = Driver::new(comp_config).run().into_result()
        else {
            panic!("expected completions for {shell}");
        };
        assert!(
            !script.contains("--shape") && !script.contains("-l shape"),
            "{shell} completions must omit --shape when not configured: {script}"
        );
    }
}

#[test]
fn shape_builder_without_resolver_keeps_shape_disabled() {
    let config = builder::<SingleCmdArgs>()
        .unwrap()
        .cli(|cli| cli.args(["--shape"]))
        .shape(|s| s.default_depth(3))
        .build();
    let err = Driver::new(config).run().unwrap_err();
    assert!(matches!(err, DriverError::Failed { .. }));
    assert!(err.to_string().contains("unknown flag: --shape"));
}

// ============================================================================
// Tests: Single-command CLI + root_shape wrapper
// ============================================================================

#[test]
fn single_command_cli_resolves_root_shape_and_bypasses_required_args() {
    let config = builder::<SingleCmdArgs>()
        .unwrap()
        .cli(|cli| cli.args(["--shape"]))
        .help(|h| h.program_name("demo"))
        .shape(|s| {
            s.resolver(|shape| {
                shape
                    .is_shape(SingleCmdArgs::SHAPE)
                    .then_some(ResourceRecord::SHAPE)
            })
        })
        .build();

    let err = Driver::new(config).run().unwrap_err();
    assert!(err.is_shape());
    assert!(err.is_success());
    assert_eq!(err.exit_code(), 0);
    let text = strip(err.shape_text().unwrap());
    assert!(text.contains("ResourceRecord (struct)"), "{text}");
    assert!(text.contains("id: ResourceId"), "{text}");
    assert!(text.contains("owner: Option<Owner>"), "{text}");
    assert!(text.contains("labels: HashMap<String, String>"), "{text}");
    assert!(
        text.contains("ResourceId (transparent -> String)"),
        "{text}"
    );
    assert!(text.contains("ProvisioningState (enum)"), "{text}");
    assert!(text.contains("Succeeded"), "{text}");
    assert!(text.contains("Failed.message: String"), "{text}");
    assert!(text.contains("Redirect: ResourceId"), "{text}");
    assert!(text.contains("Owner (struct)"), "{text}");
    // At default depth 2, TagDetail (depth 2 under Owner) is not expanded yet.
    assert!(!text.contains("TagDetail (struct)"), "{text}");
}

#[test]
fn wrapped_single_command_respects_help_root_shape() {
    let config = builder::<WrappedEnvelope<InnerSingleCmd>>()
        .unwrap()
        .cli(|cli| cli.args(["--shape"]))
        .help(|h| h.program_name("wrapped").root_shape(InnerSingleCmd::SHAPE))
        .shape(|s| {
            s.resolver(|shape| {
                shape
                    .is_shape(InnerSingleCmd::SHAPE)
                    .then_some(Owner::SHAPE)
            })
        })
        .build();

    let err = Driver::new(config).run().unwrap_err();
    assert!(err.is_shape());
    let text = strip(err.shape_text().unwrap());
    assert!(text.contains("Owner (struct)"), "{text}");
    assert!(text.contains("TagDetail (struct)"), "{text}");
}

// ============================================================================
// Tests: Nested subcommands, aliases, positions, recursive types, runtime mounts
// ============================================================================

#[test]
fn nested_subcommands_aliases_and_flag_positions_resolve_leaf_shape() {
    for args in [
        &["user", "show", "--shape"][..],
        &["--shape", "user", "show"][..],
        &["user", "--shape", "show"][..],
        &["u", "s", "--shape"][..],
        &["user", "show", "--format", "json", "--shape"][..],
    ] {
        let config = builder::<NestedCli>()
            .unwrap()
            .cli(|cli| cli.args(args.iter().copied()).strict())
            .help(|h| h.program_name("demo"))
            .shape(|s| s.resolver(nested_resolver))
            .build();

        let err = Driver::new(config).run().unwrap_err();
        assert!(
            err.is_shape(),
            "args {args:?} should return DriverError::Shape, got: {err:?}"
        );
        let text = strip(err.shape_text().unwrap());
        assert!(
            text.contains("ResourceRecord (struct)"),
            "args {args:?} should resolve UserShowArgs -> ResourceRecord, got:\n{text}"
        );
    }
}

#[test]
fn recursive_output_shape_terminates_cleanly() {
    let config = builder::<NestedCli>()
        .unwrap()
        .cli(|cli| cli.args(["tree", "--shape=10"]))
        .help(|h| h.program_name("demo"))
        .shape(|s| s.resolver(nested_resolver))
        .build();

    let err = Driver::new(config).run().unwrap_err();
    assert!(err.is_shape());
    let text = strip(err.shape_text().unwrap());
    assert_eq!(text.matches("RecursiveNode (struct)").count(), 1, "{text}");
    assert!(text.contains("next: Option<RecursiveNode>"), "{text}");
    assert!(text.contains("children: Vec<RecursiveNode>"), "{text}");
}

#[test]
fn runtime_mounted_command_and_nested_subcommand_resolve_shape() {
    let make_config = |args: &[&str]| {
        let mut config = builder::<NestedCli>()
            .unwrap()
            .cli(|cli| cli.args(args.iter().copied()).strict())
            .help(|h| h.program_name("demo"))
            .shape(|s| s.resolver(nested_resolver))
            .build();
        config
            .schema
            .mount_top_level("inventory", &["inv"], MountedInventoryArgs::SHAPE)
            .unwrap();
        config
    };

    // Mount group with its own default handler output shape
    let err = Driver::new(make_config(&["inv", "--shape"]))
        .run()
        .unwrap_err();
    assert!(err.is_shape());
    let text = strip(err.shape_text().unwrap());
    assert!(text.contains("GroupSummary (struct)"), "{text}");

    // Nested leaf inside mounted command
    let err = Driver::new(make_config(&["inv", "inspect", "--shape"]))
        .run()
        .unwrap_err();
    assert!(err.is_shape());
    let text = strip(err.shape_text().unwrap());
    assert!(text.contains("Owner (struct)"), "{text}");
}

#[test]
fn invalid_subcommand_with_shape_reports_error_instead_of_root_shape() {
    for args in [&["bogus", "--shape"][..], &["--shape", "bogus"][..]] {
        let config = builder::<NestedCli>()
            .unwrap()
            .cli(|cli| cli.args(args.iter().copied()).strict())
            .help(|h| h.program_name("demo"))
            .shape(|s| s.resolver(nested_resolver))
            .build();
        let err = Driver::new(config).run().unwrap_err();
        assert!(
            matches!(err, DriverError::Failed { .. }),
            "args {args:?} should fail on invalid subcommand, got: {err:?}"
        );
    }
}

// ============================================================================
// Tests: Depth control, invalid --shape=<bad>, non-greedy token handling
// ============================================================================

#[test]
fn inline_depth_override_controls_expansion_and_validates_input() {
    // --shape=1 on Vec<ResourceRecord> only shows Vec<ResourceRecord> (not ResourceRecord)
    let depth_1_config = builder::<NestedCli>()
        .unwrap()
        .cli(|cli| cli.args(["user", "ls", "--shape=1"]))
        .shape(|s| s.resolver(nested_resolver))
        .build();
    let depth_1 = strip(
        Driver::new(depth_1_config)
            .run()
            .unwrap_err()
            .shape_text()
            .unwrap(),
    );
    assert!(depth_1.contains("Vec<ResourceRecord> (list)"), "{depth_1}");
    assert!(depth_1.contains("item: ResourceRecord"), "{depth_1}");
    assert!(!depth_1.contains("ResourceRecord (struct)"), "{depth_1}");

    // Default --shape (depth 2) expands ResourceRecord, not Owner
    let depth_2_config = builder::<NestedCli>()
        .unwrap()
        .cli(|cli| cli.args(["user", "ls", "--shape"]))
        .shape(|s| s.resolver(nested_resolver))
        .build();
    let depth_2 = strip(
        Driver::new(depth_2_config)
            .run()
            .unwrap_err()
            .shape_text()
            .unwrap(),
    );
    assert!(depth_2.contains("ResourceRecord (struct)"), "{depth_2}");
    assert!(!depth_2.contains("Owner (struct)"), "{depth_2}");

    // --shape=3 expands Owner too
    let depth_3_config = builder::<NestedCli>()
        .unwrap()
        .cli(|cli| cli.args(["user", "ls", "--shape=3"]))
        .shape(|s| s.resolver(nested_resolver))
        .build();
    let depth_3 = strip(
        Driver::new(depth_3_config)
            .run()
            .unwrap_err()
            .shape_text()
            .unwrap(),
    );
    assert!(depth_3.contains("ResourceRecord (struct)"), "{depth_3}");
    assert!(depth_3.contains("Owner (struct)"), "{depth_3}");

    // Invalid depths return clean diagnostics
    for bad in ["--shape=abc", "--shape=0", "--shape=-1", "--shape="] {
        let bad_config = builder::<NestedCli>()
            .unwrap()
            .cli(|cli| cli.args(["user", "ls", bad]))
            .shape(|s| s.resolver(nested_resolver))
            .build();
        let err = Driver::new(bad_config).run().unwrap_err();
        assert!(
            matches!(err, DriverError::Failed { .. }),
            "{bad} must fail cleanly, got: {err:?}"
        );
        let rendered = err.to_string();
        assert!(
            rendered.contains("positive integer"),
            "{bad} diagnostic should explain positive integer requirement: {rendered}"
        );
    }
}

#[test]
fn shape_flag_does_not_greedily_consume_following_tokens() {
    // With default_depth(1), passing `--shape 3` must NOT treat `3` as depth 3;
    // `3` is consumed by the optional positional `filter`, leaving depth at 1.
    let config = builder::<SingleCmdArgs>()
        .unwrap()
        .cli(|cli| cli.args(["--shape", "3"]))
        .shape(|s| {
            s.default_depth(1).resolver(|shape| {
                shape
                    .is_shape(SingleCmdArgs::SHAPE)
                    .then_some(ResourceRecord::SHAPE)
            })
        })
        .build();
    let text = strip(Driver::new(config).run().unwrap_err().shape_text().unwrap());
    assert!(text.contains("ResourceRecord (struct)"), "{text}");
    assert!(
        !text.contains("Owner (struct)"),
        "`--shape 3` must not consume `3` as depth 3:\n{text}"
    );

    // On a command group expecting a subcommand, `--shape 3` fails on unexpected `3`.
    let group_config = builder::<NestedCli>()
        .unwrap()
        .cli(|cli| cli.args(["--shape", "3"]))
        .shape(|s| s.resolver(nested_resolver))
        .build();
    let err = Driver::new(group_config).run().unwrap_err();
    assert!(
        matches!(err, DriverError::Failed { .. }),
        "`--shape 3` on command group must reject `3` as unexpected argument, got: {err:?}"
    );
}

#[test]
fn double_dash_treats_shape_as_positional_literal() {
    let config = builder::<SingleCmdArgs>()
        .unwrap()
        .cli(|cli| cli.args(["--id", "abc", "--", "--shape"]))
        .shape(|s| {
            s.resolver(|shape| {
                shape
                    .is_shape(SingleCmdArgs::SHAPE)
                    .then_some(ResourceRecord::SHAPE)
            })
        })
        .build();
    let parsed = Driver::new(config).run().into_result().unwrap().get();
    assert_eq!(parsed.id, "abc");
    assert_eq!(parsed.filter.as_deref(), Some("--shape"));
}

// ============================================================================
// Tests: Resolver returning None (leaf vs command group) & custom formatter
// ============================================================================

#[test]
fn resolver_returning_none_explains_command_group_and_leaf_cleanly() {
    // Command group `user` has no output shape -> lists child subcommands
    let group_config = builder::<NestedCli>()
        .unwrap()
        .cli(|cli| cli.args(["user", "--shape"]))
        .help(|h| h.program_name("demo"))
        .shape(|s| s.resolver(nested_resolver))
        .build();
    let group_err = Driver::new(group_config).run().unwrap_err();
    assert!(group_err.is_shape());
    assert_eq!(group_err.exit_code(), 0);
    let group_text = strip(group_err.shape_text().unwrap());
    assert!(
        group_text.contains("demo user is a command group"),
        "{group_text}"
    );
    assert!(group_text.contains("list"), "{group_text}");
    assert!(group_text.contains("show"), "{group_text}");

    // Leaf `status` has no output shape and no subcommands
    let leaf_config = builder::<NestedCli>()
        .unwrap()
        .cli(|cli| cli.args(["status", "--shape"]))
        .help(|h| h.program_name("demo"))
        .shape(|s| s.resolver(nested_resolver))
        .build();
    let leaf_err = Driver::new(leaf_config).run().unwrap_err();
    assert!(leaf_err.is_shape());
    assert_eq!(leaf_err.exit_code(), 0);
    let leaf_text = strip(leaf_err.shape_text().unwrap());
    assert_eq!(leaf_text, "demo status does not declare an output shape.");
}

#[test]
fn custom_formatter_hook_overrides_default_renderer() {
    let config = builder::<NestedCli>()
        .unwrap()
        .cli(|cli| cli.args(["user", "show", "--shape=4"]))
        .shape(|s| {
            s.resolver(nested_resolver)
                .formatter(|shape, depth| format!("CUSTOM:{}:depth={depth}", shape.type_identifier))
        })
        .build();

    let err = Driver::new(config).run().unwrap_err();
    assert!(err.is_shape());
    assert_eq!(err.shape_text(), Some("CUSTOM:ResourceRecord:depth=4"));
}

// ============================================================================
// Tests: --help and --completions include --shape when configured
// ============================================================================

#[test]
fn help_and_completions_include_shape_when_configured() {
    let help_config = builder::<NestedCli>()
        .unwrap()
        .cli(|cli| cli.args(["user", "show", "--help"]))
        .help(|h| h.program_name("demo"))
        .shape(|s| s.default_depth(3).resolver(nested_resolver))
        .build();
    let Err(DriverError::Help { text, .. }) = Driver::new(help_config).run().into_result() else {
        panic!("expected subcommand help");
    };
    let help_plain = strip(&text);
    assert!(help_plain.contains("--shape[=<DEPTH>]"), "{help_plain}");
    assert!(help_plain.contains("[Default: `3`]"), "{help_plain}");

    for shell in ["bash", "zsh", "fish", "powershell", "pwsh"] {
        let comp_config = builder::<NestedCli>()
            .unwrap()
            .cli(|cli| cli.args(["--completions", shell]))
            .help(|h| h.program_name("demo"))
            .shape(|s| s.resolver(nested_resolver))
            .build();
        let Err(DriverError::Completions { script }) = Driver::new(comp_config).run().into_result()
        else {
            panic!("expected completions for {shell}");
        };
        assert!(
            script.contains("--shape") || script.contains("-l shape"),
            "{shell} completions should include --shape when configured:\n{script}"
        );
    }
}

#[test]
fn user_defined_shape_flag_is_preserved_without_duplication() {
    #[derive(Debug, Facet)]
    struct DrawArgs {
        /// Geometric shape to draw.
        #[facet(figue::named)]
        shape: String,
        #[facet(flatten)]
        builtins: FigueBuiltins,
    }

    let config = builder::<DrawArgs>()
        .unwrap()
        .cli(|cli| cli.args(["--shape", "circle"]))
        .shape(|s| s.resolver(|_| Some(Owner::SHAPE)))
        .build();
    let parsed = Driver::new(config).run().into_result().unwrap().get();
    assert_eq!(parsed.shape, "circle");

    let help_config = builder::<DrawArgs>()
        .unwrap()
        .cli(|cli| cli.args(["--help"]))
        .shape(|s| s.resolver(|_| Some(Owner::SHAPE)))
        .build();
    let Err(DriverError::Help { text, .. }) = Driver::new(help_config).run().into_result() else {
        panic!("expected help");
    };
    let plain = strip(&text);
    assert_eq!(
        plain.matches("--shape").count(),
        1,
        "help must not duplicate --shape when user defines --shape:\n{plain}"
    );
}

#[test]
fn public_generate_shape_description_renders_shape() {
    let rendered = strip(&generate_shape_description(ResourceRecord::SHAPE, 2));
    assert!(rendered.contains("ResourceRecord (struct)"), "{rendered}");
    assert!(rendered.contains("Owner (struct)"), "{rendered}");
}

// ============================================================================
// Tests: Opt-in top-level `shape` command (`shape list` / `shape show <NAME>`)
// ============================================================================

mod alpha_domain {
    use facet::Facet;

    #[derive(Clone, Facet)]
    pub struct SharedConfig {
        pub alpha_only: String,
    }
}

mod beta_domain {
    use facet::Facet;

    #[derive(Clone, Facet)]
    pub struct SharedConfig {
        pub beta_only: bool,
    }
}

#[test]
fn shape_command_is_disabled_by_default_and_when_only_resolver_is_set() {
    // Neither flag nor command configured
    let config = builder::<NestedCli>()
        .unwrap()
        .cli(|cli| cli.args(["shape", "list"]).strict())
        .help(|h| h.program_name("demo"))
        .build();
    let err = Driver::new(config).run().unwrap_err();
    assert!(matches!(err, DriverError::Failed { .. }));

    // Only `.resolver(...)` configured -> `--shape` enabled, top-level `shape` command still disabled
    let resolver_only = builder::<NestedCli>()
        .unwrap()
        .cli(|cli| cli.args(["shape", "list"]).strict())
        .help(|h| h.program_name("demo"))
        .shape(|s| s.resolver(nested_resolver))
        .build();
    let err = Driver::new(resolver_only).run().unwrap_err();
    assert!(matches!(err, DriverError::Failed { .. }));

    let help_config = builder::<NestedCli>()
        .unwrap()
        .cli(|cli| cli.args(["--help"]))
        .help(|h| h.program_name("demo"))
        .shape(|s| s.resolver(nested_resolver))
        .build();
    let Err(DriverError::Help { text, .. }) = Driver::new(help_config).run().into_result() else {
        panic!("expected help");
    };
    let plain = strip(&text);
    assert!(plain.contains("--shape[=<DEPTH>]"), "{plain}");
    assert!(
        !plain.contains("\n    shape\n"),
        "resolver-only config should not inject top-level `shape` command:\n{plain}"
    );
}

#[test]
fn shape_list_and_show_work_with_explicit_shapes_and_single_command_cli() {
    let make_config = |args: &[&str]| {
        builder::<SingleCmdArgs>()
            .unwrap()
            .cli(|cli| cli.args(args.iter().copied()).strict())
            .help(|h| h.program_name("demo"))
            .shape(|s| {
                s.shapes([
                    ResourceRecord::SHAPE,
                    Owner::SHAPE,
                    ProvisioningState::SHAPE,
                    ResourceId::SHAPE,
                ])
            })
            .build()
    };

    // `demo shape list` bypasses required `--id` and lists sorted domain shapes
    let list_err = Driver::new(make_config(&["shape", "list"]))
        .run()
        .unwrap_err();
    assert!(list_err.is_shape());
    assert_eq!(list_err.exit_code(), 0);
    let list_text = strip(list_err.shape_text().unwrap());
    assert!(list_text.contains("Owner (struct)"), "{list_text}");
    assert!(
        list_text.contains("ProvisioningState (enum)"),
        "{list_text}"
    );
    assert!(
        list_text.contains("ResourceId (transparent -> String)"),
        "{list_text}"
    );
    assert!(list_text.contains("ResourceRecord (struct)"), "{list_text}");

    // Filtered list (case-insensitive)
    let filtered = strip(
        Driver::new(make_config(&["shape", "list", "resource"]))
            .run()
            .unwrap_err()
            .shape_text()
            .unwrap(),
    );
    assert!(filtered.contains("ResourceId"), "{filtered}");
    assert!(filtered.contains("ResourceRecord"), "{filtered}");
    assert!(!filtered.contains("Owner"), "{filtered}");

    // `demo shape show ResourceRecord` uses default depth 2
    let show_default = strip(
        Driver::new(make_config(&["shape", "show", "ResourceRecord"]))
            .run()
            .unwrap_err()
            .shape_text()
            .unwrap(),
    );
    assert!(
        show_default.contains("ResourceRecord (struct)"),
        "{show_default}"
    );
    assert!(show_default.contains("Owner (struct)"), "{show_default}");
    assert!(
        !show_default.contains("TagDetail (struct)"),
        "{show_default}"
    );

    // `--depth 3` and `-d 1` override traversal depth cleanly
    let show_deep = strip(
        Driver::new(make_config(&[
            "shape",
            "show",
            "ResourceRecord",
            "--depth",
            "3",
        ]))
        .run()
        .unwrap_err()
        .shape_text()
        .unwrap(),
    );
    assert!(show_deep.contains("TagDetail (struct)"), "{show_deep}");

    let show_shallow = strip(
        Driver::new(make_config(&["shape", "show", "resourcerecord", "-d", "1"]))
            .run()
            .unwrap_err()
            .shape_text()
            .unwrap(),
    );
    assert!(
        show_shallow.contains("ResourceRecord (struct)"),
        "{show_shallow}"
    );
    assert!(!show_shallow.contains("Owner (struct)"), "{show_shallow}");
}

#[test]
fn shape_command_auto_discovers_resolved_command_output_and_optional_input_shapes() {
    let make_config = |args: &[&str], include_inputs: bool| {
        let mut config = builder::<NestedCli>()
            .unwrap()
            .cli(|cli| cli.args(args.iter().copied()).strict())
            .help(|h| h.program_name("demo"))
            .shape(|s| {
                s.resolver(nested_resolver)
                    .enable_command(true)
                    .include_command_input_shapes(include_inputs)
            })
            .build();
        config
            .schema
            .mount_top_level("inventory", &["inv"], MountedInventoryArgs::SHAPE)
            .unwrap();
        config
    };

    // Outputs discovered across static subcommands AND runtime-mounted subcommands
    // (including unwrapping `Vec<ResourceRecord>` to `ResourceRecord`)
    let list_text = strip(
        Driver::new(make_config(&["shape", "list"], false))
            .run()
            .unwrap_err()
            .shape_text()
            .unwrap(),
    );
    assert!(list_text.contains("ResourceRecord (struct)"), "{list_text}");
    assert!(list_text.contains("RecursiveNode (struct)"), "{list_text}");
    assert!(list_text.contains("GroupSummary (struct)"), "{list_text}");
    assert!(list_text.contains("Owner (struct)"), "{list_text}");
    assert!(!list_text.contains("UserShowArgs"), "{list_text}");

    // With include_command_input_shapes(true), command argument structs are included too
    let with_inputs = strip(
        Driver::new(make_config(&["shape", "list"], true))
            .run()
            .unwrap_err()
            .shape_text()
            .unwrap(),
    );
    assert!(
        with_inputs.contains("UserShowArgs (struct)"),
        "{with_inputs}"
    );
    assert!(
        with_inputs.contains("MountedInspectArgs (struct)"),
        "{with_inputs}"
    );

    // Can inspect discovered type via `shape show`
    let show_text = strip(
        Driver::new(make_config(&["shape", "show", "GroupSummary"], false))
            .run()
            .unwrap_err()
            .shape_text()
            .unwrap(),
    );
    assert!(show_text.contains("GroupSummary (struct)"), "{show_text}");
    assert!(show_text.contains("group_name: String"), "{show_text}");
}

#[test]
fn shape_show_handles_disambiguation_qualified_names_and_errors() {
    let make_config = |args: &[&str]| {
        builder::<NestedCli>()
            .unwrap()
            .cli(|cli| cli.args(args.iter().copied()).strict())
            .help(|h| h.program_name("demo"))
            .shape(|s| {
                s.catalogue(|| {
                    [
                        figue::ShapeEntry::new(alpha_domain::SharedConfig::SHAPE)
                            .with_qualified_name("demo::alpha::SharedConfig"),
                        figue::ShapeEntry::new(beta_domain::SharedConfig::SHAPE)
                            .with_qualified_name("demo::beta::SharedConfig"),
                        figue::ShapeEntry::new(ResourceRecord::SHAPE),
                    ]
                })
            })
            .build()
    };

    // Ambiguous short name reports both qualified candidates
    let ambig = Driver::new(make_config(&["shape", "show", "SharedConfig"]))
        .run()
        .unwrap_err();
    assert!(matches!(ambig, DriverError::Failed { .. }));
    let ambig_msg = ambig.to_string();
    assert!(ambig_msg.contains("ambiguous"), "{ambig_msg}");
    assert!(
        ambig_msg.contains("demo::alpha::SharedConfig"),
        "{ambig_msg}"
    );
    assert!(
        ambig_msg.contains("demo::beta::SharedConfig"),
        "{ambig_msg}"
    );

    // Suffix match disambiguates cleanly
    let alpha_text = strip(
        Driver::new(make_config(&["shape", "show", "alpha::SharedConfig"]))
            .run()
            .unwrap_err()
            .shape_text()
            .unwrap(),
    );
    assert!(alpha_text.contains("alpha_only: String"), "{alpha_text}");

    // Exact qualified name works too
    let beta_text = strip(
        Driver::new(make_config(&["shape", "show", "demo::beta::SharedConfig"]))
            .run()
            .unwrap_err()
            .shape_text()
            .unwrap(),
    );
    assert!(beta_text.contains("beta_only: bool"), "{beta_text}");

    // Unknown name suggests closest match and hints `demo shape list`
    let unknown = Driver::new(make_config(&["shape", "show", "ResourceRecrod"]))
        .run()
        .unwrap_err();
    assert!(matches!(unknown, DriverError::Failed { .. }));
    let unknown_msg = unknown.to_string();
    assert!(unknown_msg.contains("ResourceRecord"), "{unknown_msg}");
    assert!(unknown_msg.contains("demo shape list"), "{unknown_msg}");

    // Missing <NAME> and invalid --depth fail cleanly
    for bad_args in [
        &["shape", "show"][..],
        &["shape", "show", "ResourceRecord", "--depth", "abc"][..],
        &["shape", "show", "ResourceRecord", "--depth=0"][..],
        &["shape", "unknown"][..],
    ] {
        let err = Driver::new(make_config(bad_args)).run().unwrap_err();
        assert!(
            matches!(err, DriverError::Failed { .. }),
            "args {bad_args:?} should fail cleanly, got: {err:?}"
        );
    }
}

#[test]
fn shape_command_help_and_completions_integrate_cleanly() {
    let make_config = |args: &[&str]| {
        builder::<NestedCli>()
            .unwrap()
            .cli(|cli| cli.args(args.iter().copied()).strict())
            .help(|h| h.program_name("demo"))
            .shape(|s| {
                s.default_depth(3)
                    .resolver(nested_resolver)
                    .enable_command(true)
            })
            .build()
    };

    // Root --help includes `shape` under COMMANDS and `--shape[=<DEPTH>]` under OPTIONS
    let Err(DriverError::Help {
        text: root_help, ..
    }) = Driver::new(make_config(&["--help"])).run().into_result()
    else {
        panic!("expected root help");
    };
    let root_plain = strip(&root_help);
    assert!(root_plain.contains("--shape[=<DEPTH>]"), "{root_plain}");
    assert!(root_plain.contains("shape"), "{root_plain}");
    assert!(
        root_plain.contains("Inspect domain data shapes."),
        "{root_plain}"
    );

    // `demo shape`, `demo shape --help`, `demo shape list --help`, `demo shape show --help`
    for args in [
        &["shape"][..],
        &["shape", "--help"][..],
        &["--help", "shape"][..],
    ] {
        let Err(DriverError::Help { text, .. }) =
            Driver::new(make_config(args)).run().into_result()
        else {
            panic!("expected shape help for {args:?}");
        };
        let plain = strip(&text);
        assert!(plain.contains("demo shape"), "{plain}");
        assert!(plain.contains("list"), "{plain}");
        assert!(plain.contains("show"), "{plain}");
    }

    let Err(DriverError::Help {
        text: show_help, ..
    }) = Driver::new(make_config(&["shape", "show", "--help"]))
        .run()
        .into_result()
    else {
        panic!("expected shape show help");
    };
    let show_plain = strip(&show_help);
    assert!(show_plain.contains("demo shape show"), "{show_plain}");
    assert!(show_plain.contains("--depth"), "{show_plain}");
    assert!(show_plain.contains("[Default: `3`]"), "{show_plain}");

    // Completions include `shape` subcommand and its `list`/`show` children across all shells
    for shell in ["bash", "zsh", "fish", "powershell", "pwsh"] {
        let Err(DriverError::Completions { script }) =
            Driver::new(make_config(&["--completions", shell]))
                .run()
                .into_result()
        else {
            panic!("expected {shell} completions");
        };
        assert!(
            script.contains("shape") && script.contains("list") && script.contains("show"),
            "{shell} completions should include `shape`, `list`, and `show`:\n{script}"
        );
        assert!(
            script.contains("--depth") || script.contains("-l depth"),
            "{shell} completions should include `--depth` for `shape show`:\n{script}"
        );
    }
}

#[test]
fn user_defined_shape_subcommand_takes_precedence_over_builtin_shape_command() {
    #[derive(Debug, Facet)]
    struct CustomShapeCli {
        #[facet(flatten)]
        builtins: FigueBuiltins,
        #[facet(figue::subcommand)]
        command: CustomShapeCommand,
    }

    #[derive(Debug, Facet, PartialEq, Eq)]
    #[repr(u8)]
    enum CustomShapeCommand {
        /// User's own shape command.
        Shape {
            #[facet(figue::positional)]
            kind: String,
        },
    }

    let config = builder::<CustomShapeCli>()
        .unwrap()
        .cli(|cli| cli.args(["shape", "hexagon"]).strict())
        .help(|h| h.program_name("geo"))
        .shape(|s| s.shapes([ResourceRecord::SHAPE]))
        .build();
    let parsed = Driver::new(config).run().into_result().unwrap().get();
    assert_eq!(
        parsed.command,
        CustomShapeCommand::Shape {
            kind: "hexagon".to_string()
        }
    );

    // Help must list `shape` once (the user's command), never duplicated
    let help_config = builder::<CustomShapeCli>()
        .unwrap()
        .cli(|cli| cli.args(["--help"]))
        .help(|h| h.program_name("geo"))
        .shape(|s| s.shapes([ResourceRecord::SHAPE]))
        .build();
    let Err(DriverError::Help { text, .. }) = Driver::new(help_config).run().into_result() else {
        panic!("expected help");
    };
    let plain = strip(&text);
    assert!(plain.contains("User's own shape command."), "{plain}");
    assert!(!plain.contains("Inspect domain data shapes."), "{plain}");
}
