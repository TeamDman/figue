use facet::Facet;
use figue::{
    CliHelpMode, CommandRegistry, Config, ConfigFormat, ConfigFormatError, ConfigValue, Driver,
    FigueBuiltins, Inspection, InspectionOutput, OutputContext, OutputFormatInfo,
    OutputFormatRegistry, OutputReceipt, OutputShape, ParseOutcome, builder,
};

#[derive(Debug, Facet)]
struct Host {
    #[facet(flatten)]
    builtins: FigueBuiltins,
    /// Result presentation.
    #[facet(figue::named, figue::short = 'o', default)]
    output_format: Option<String>,
    /// Globally enable verbose output.
    #[facet(figue::named, figue::alias = "loud", default)]
    verbose: bool,
    #[facet(figue::subcommand)]
    command: Option<HostCommand>,
}

#[derive(Debug, Facet)]
#[repr(u8)]
enum HostCommand {
    Status,
    Echo(Echo),
}

#[derive(Debug, Facet)]
struct Echo {
    #[facet(figue::positional)]
    value: String,
    /// Shadows the root spelling but not its alias.
    #[facet(figue::named, default)]
    verbose: String,
}

#[derive(Debug, Facet)]
struct Source {
    #[facet(figue::subcommand)]
    command: SourceCommand,
}

#[derive(Debug, Facet)]
#[repr(u8)]
enum SourceCommand {
    Add(Add),
}

#[derive(Debug, Facet)]
struct Add {
    #[facet(figue::subcommand)]
    source: SourceType,
}

#[derive(Debug, Facet)]
#[repr(u8)]
enum SourceType {
    /// Register a bare Git archive.
    Git {
        #[facet(figue::named)]
        git_dir: String,
    },
    /// Register a filesystem root.
    Filesystem {
        #[facet(figue::named)]
        path: String,
    },
}

#[derive(Debug, Clone, Facet, PartialEq, Eq)]
struct Sample {
    label: String,
    femtoseconds: i128,
}

fn formats() -> OutputFormatRegistry {
    let mut formats = OutputFormatRegistry::new();
    formats
        .register(
            OutputFormatInfo {
                id: "report-csv".into(),
                description: "Example CSV".into(),
                media_type: "text/csv".into(),
            },
            |peek, _| {
                let value = peek
                    .get::<Sample>()
                    .map_err(|error| figue::OutputFormatError::new(error.to_string()))?;
                Ok(format!(
                    "label,femtoseconds\n{},{}",
                    value.label, value.femtoseconds
                ))
            },
        )
        .unwrap();
    formats
}

fn host(args: &[&str]) -> Config<Host> {
    let mut config = builder::<Host>()
        .unwrap()
        .cli(|cli| cli.args(args.iter().copied()).strict())
        .help(|help| help.program_name("teamy-test").version("0.1.0"))
        .version_metadata(figue::CliBuildMetadata {
            semver: Some("0.1.0".into()),
            worktree_state: Some(figue::CliWorktreeState::Clean),
            ..Default::default()
        })
        .shape(|shape| {
            shape
                .shapes([Sample::SHAPE])
                .resolver(|_| Some(Sample::SHAPE))
        })
        .build();
    formats().bind(&mut config.schema).unwrap();
    config
}

fn families() -> CommandRegistry {
    let mut registry = CommandRegistry::new();
    registry.register::<Source>("source", &["src"]).unwrap();
    registry
}

fn inspect(args: &[&str]) -> Inspection {
    match families().run_inspected(host(args)).unwrap().unwrap() {
        ParseOutcome::Inspect(result) => *result,
        ParseOutcome::Invoke(_) => panic!("expected inspection"),
    }
}

#[test]
fn registered_family_can_be_inspected_without_operand_and_decoded_by_alias() {
    let result = inspect(&["src", "add", "git", "--help", "--output-format", "json"]);
    assert_eq!(result.requested_format.as_deref(), Some("json"));
    let actual = result.render(&formats(), OutputContext::default()).unwrap();
    let help: figue::CliHelpOutput = facet_json::from_str(&actual).unwrap();
    assert_eq!(help.target, ["source", "add", "git"]);
    assert_eq!(help.mode, CliHelpMode::Command);
    assert!(help.commands[0].arguments.iter().any(|arg| arg.required && arg.spellings.iter().any(|spelling| spelling == "--git-dir")));
    assert!(
        help.commands[0]
            .arguments
            .iter()
            .any(|arg| arg.enum_values.contains(&"report-csv".to_owned()))
    );
    let ParseOutcome::Invoke(output) = families()
        .run_inspected(host(&[
            "src",
            "add",
            "git",
            "--git-dir",
            "G:/example.git",
            "--verbose",
        ]))
        .unwrap()
        .unwrap()
    else {
        panic!("expected invocation");
    };
    assert!(output.value.host.verbose);
    assert!(output.value.host.command.is_none());
    let family = output.value.family.unwrap();
    assert_eq!(family.name(), "source");
    let Some(Source {
        command:
            SourceCommand::Add(Add {
                source: SourceType::Git { git_dir },
            }),
    }) = family.downcast_ref::<Source>()
    else {
        panic!("incorrect family payload");
    };
    assert_eq!(git_dir, "G:/example.git");
    let ParseOutcome::Invoke(output) = families()
        .run_inspected(host(&["source", "add", "filesystem", "--path", "G:/files"]))
        .unwrap()
        .unwrap()
    else {
        panic!("expected invocation")
    };
    assert!(
        matches!(output.value.family.unwrap().downcast_ref::<Source>(), Some(Source { command: SourceCommand::Add(Add { source: SourceType::Filesystem { path } }) }) if path == "G:/files")
    );
}

#[test]
fn partial_help_does_not_steal_values_or_end_of_options_and_bad_paths_fail() {
    assert!(
        families()
            .run_inspected(host(&["source", "nonsense", "--help"]))
            .unwrap()
            .is_err()
    );
    assert!(
        families()
            .run_inspected(host(&["source", "add", "git", "--path", "G:/other"]))
            .unwrap()
            .is_err()
    );
    let ParseOutcome::Invoke(output) = families()
        .run_inspected(host(&["source", "add", "git", "--git-dir", "--help"]))
        .unwrap()
        .unwrap()
    else {
        panic!("--help was a value");
    };
    let family = output.value.family.unwrap();
    let Some(Source {
        command:
            SourceCommand::Add(Add {
                source: SourceType::Git { git_dir },
            }),
    }) = family.downcast_ref::<Source>()
    else {
        panic!("incorrect family payload");
    };
    assert_eq!(git_dir, "--help");
    let ParseOutcome::Invoke(output) = families()
        .run_inspected(host(&["echo", "--", "--help"]))
        .unwrap()
        .unwrap()
    else {
        panic!("--help after -- was not a value");
    };
    assert!(
        matches!(output.value.host.command, Some(HostCommand::Echo(Echo { value, .. })) if value == "--help")
    );
}

#[test]
fn registry_rejects_collisions_transactionally() {
    let mut registry = families();
    assert!(registry.register::<Source>("other", &["source"]).is_err());
    registry.register::<Source>("zzz", &["status"]).unwrap();
    let mut config = host(&["status"]);
    assert!(registry.mount(&mut config.schema).is_err());
    assert!(config.schema.args().find_subcommand("source").is_none());
    let output = Driver::new(config).run().into_result().unwrap();
    assert!(matches!(output.value.command, Some(HostCommand::Status)));
}

#[test]
fn compact_help_hoists_only_the_same_visible_spelling_set_and_keeps_short_paths() {
    let result = inspect(&["help", "list"]);
    let InspectionOutput::Help(help) = result.output else {
        panic!("expected help");
    };
    let global = &help.global_args;
    assert!(global.iter().any(|row| {
        row.spellings
            .iter()
            .any(|spelling| spelling == "--output-format")
    }));
    assert!(!global.iter().any(|row| {
        row.spellings
            .iter()
            .any(|spelling| spelling.contains("verbose"))
    }));
    let echo = help
        .commands
        .iter()
        .find(|row| row.path == ["echo"])
        .unwrap();
    assert!(
        echo.arguments
            .iter()
            .any(|row| row.spellings.iter().any(|spelling| spelling == "--verbose"))
    );
    assert!(echo.arguments.iter().any(|row| {
        row.spellings
            .iter()
            .any(|spelling| spelling == "--[no-]loud")
    }));
    let text = help.render(false);
    assert_eq!(text.matches("--output-format").count(), 1);
    assert!(help.render(true).contains("\u{1b}["));
    let result = inspect(&["help", "list", "--short", "--output-format", "text"]);
    let actual = result.render(&formats(), OutputContext::default()).unwrap();
    assert_eq!(
        actual.lines().collect::<Vec<_>>(),
        [
            "teamy-test",
            "teamy-test status",
            "teamy-test echo",
            "teamy-test source add git",
            "teamy-test source add filesystem",
        ]
    );
}

#[test]
fn version_alias_and_shape_receipts_are_typed_and_honor_format() {
    for args in [
        &["--version", "--output-format", "json-short"][..],
        &["version", "--output-format", "json-short"],
    ] {
        let result = inspect(args);
        let actual = result.render(&formats(), OutputContext::default()).unwrap();
        let value: figue::CliVersionOutput = facet_json::from_str(&actual).unwrap();
        assert_eq!(value.version, "0.1.0");
        assert!(value.executable_path.is_some());
        assert_eq!(
            value.build_metadata.unwrap().semver.as_deref(),
            Some("0.1.0")
        );
    }
    let result = inspect(&["shape", "list", "Sample", "--output-format", "json-short"]);
    let output = result.render(&formats(), OutputContext::default()).unwrap();
    let list: figue::CliShapeListOutput = facet_json::from_str(&output).unwrap();
    assert_eq!(list.entries.len(), 1);
    assert_eq!(list.entries[0].shape, OutputShape::of::<Sample>());
    let result = inspect(&[
        "shape",
        "show",
        "Sample",
        "--depth",
        "1",
        "--output-format",
        "json-short",
    ]);
    let output = result.render(&formats(), OutputContext::default()).unwrap();
    let show: figue::CliShapeShowOutput = facet_json::from_str(&output).unwrap();
    assert_eq!(show.depth, 1);
    assert_eq!(show.shape.unwrap(), OutputShape::of::<Sample>());
    assert!(
        show.types[0]
            .members
            .iter()
            .any(|member| member.name == "femtoseconds")
    );
}

#[test]
fn version_alias_never_overrides_real_command_or_positional() {
    #[derive(Debug, Facet)]
    struct WithCommand {
        #[facet(flatten)]
        builtins: FigueBuiltins,
        #[facet(figue::subcommand)]
        command: VersionCommand,
    }
    #[derive(Debug, Facet)]
    #[repr(u8)]
    enum VersionCommand {
        #[facet(figue::alias = "version")]
        Real,
    }
    let config = builder::<WithCommand>()
        .unwrap()
        .cli(|cli| cli.args(["version"]))
        .build();
    let ParseOutcome::Invoke(output) = Driver::new(config).run_inspected().unwrap() else {
        panic!("real version alias lost");
    };
    assert!(matches!(output.value.command, VersionCommand::Real));
    #[derive(Debug, Facet)]
    struct Positional {
        #[facet(flatten)]
        builtins: FigueBuiltins,
        #[facet(figue::positional)]
        input: String,
    }
    let config = builder::<Positional>()
        .unwrap()
        .cli(|cli| cli.args(["version"]))
        .build();
    let ParseOutcome::Invoke(output) = Driver::new(config).run_inspected().unwrap() else {
        panic!("positional lost");
    };
    assert_eq!(output.value.input, "version");
}

#[test]
fn output_registry_preserves_exact_i128_and_unboxed_preexisting_shape() {
    let registry = formats();
    let sample = Sample {
        label: "Québec \u{1b} [literal]".into(),
        femtoseconds: i128::MAX,
    };
    let plain = registry
        .render("auto", &sample, OutputContext::default(), None)
        .unwrap();
    assert_eq!(facet_json::from_str::<Sample>(&plain).unwrap(), sample);
    assert!(!plain.contains("\u{1b}"));
    for id in ["json-boxed", "json-boxed-short"] {
        let actual = registry
            .render(id, &sample, OutputContext::default(), None)
            .unwrap();
        let value: OutputReceipt<Sample> = facet_json::from_str(&actual).unwrap();
        assert_eq!(value.value, sample);
        assert_eq!(value.shape, OutputShape::of::<Sample>());
        assert!(actual.contains(&i128::MAX.to_string()));
        let id = value.shape.taxon_schema_id.unwrap();
        assert_eq!(id.len(), 16);
        assert!(id.chars().all(|ch| ch.is_ascii_hexdigit()));
    }
    let explicit = registry
        .render(
            "ansi",
            &sample,
            OutputContext::default(),
            Some(&|_, color| {
                assert!(color);
                "\u{1b}[32mexplicit\u{1b}[0m".to_owned()
            }),
        )
        .unwrap();
    assert!(explicit.starts_with("\u{1b}[32m"));
    let safe = registry
        .render("ansi", &sample, OutputContext::default(), None)
        .unwrap();
    assert!(!safe.contains("Québec \u{1b} [literal]"));
    assert!(
        registry
            .render("does-not-exist", &sample, OutputContext::default(), None)
            .is_err()
    );
    assert!(
        registry
            .render("report-csv", &sample, OutputContext::default(), None)
            .unwrap()
            .ends_with(&i128::MAX.to_string())
    );
    assert!(
        registry
            .render("facet-boxed-short", &sample, OutputContext::default(), None)
            .unwrap()
            .contains("OutputReceipt")
    );
    let lines = Sample {
        label: "a\n  b \"quotation\"".into(),
        femtoseconds: 2,
    };
    assert!(
        registry
            .render("facet-short", &lines, OutputContext::default(), None)
            .unwrap()
            .contains(&lines.label)
    );
}

#[test]
fn format_registry_is_the_source_of_completion_candidates() {
    assert!(
        Driver::new(host(&["status", "--output-format", "unknown"]))
            .run_inspected()
            .is_err()
    );
    assert!(
        Driver::new(host(&["--help", "--output-format", "unknown"]))
            .run_inspected()
            .is_err()
    );

    let mut registry = formats();
    assert!(
        registry
            .register(
                OutputFormatInfo {
                    id: "ansi".into(),
                    description: String::new(),
                    media_type: String::new()
                },
                |_, _| Ok(String::new())
            )
            .is_err()
    );
    assert!(
        registry
            .register(
                OutputFormatInfo {
                    id: "Bad Name".into(),
                    description: String::new(),
                    media_type: String::new()
                },
                |_, _| Ok(String::new())
            )
            .is_err()
    );
    for shell in ["pwsh", "bash", "zsh", "fish"] {
        let mut config = host(&["--completions", shell]);
        families().mount(&mut config.schema).unwrap();
        let error = Driver::new(config).run().unwrap_err();
        let figue::DriverError::Completions { script } = error else {
            panic!("expected completions");
        };
        assert!(
            script.contains("report-csv")
                && script.contains("json-boxed")
                && script.contains("source"),
            "missing runtime choices for {shell}"
        );
    }
}

#[test]
fn pure_inspections_never_open_config_format_or_decode_required_arguments() {
    #[derive(Facet)]
    struct Settings {
        required: String,
    }
    #[derive(Facet)]
    struct WithFile {
        #[facet(figue::config)]
        settings: Settings,
        #[facet(figue::named)]
        required_operand: String,
        #[facet(flatten)]
        builtins: FigueBuiltins,
    }
    struct PanicFormat;
    impl ConfigFormat for PanicFormat {
        fn extensions(&self) -> &[&str] {
            &["panicfmt"]
        }
        fn parse(&self, _: &str) -> Result<ConfigValue, ConfigFormatError> {
            panic!("inspection read config file");
        }
    }
    let file = tempfile::Builder::new()
        .suffix(".panicfmt")
        .tempfile()
        .unwrap();
    let path = file.path().to_str().unwrap();
    for flag in ["--help", "--version"] {
        let config = builder::<WithFile>()
            .unwrap()
            .cli(|cli| cli.args(["--settings", path, flag]))
            .file(|file| file.format(PanicFormat))
            .build();
        assert!(matches!(
            Driver::new(config).run_inspected().unwrap(),
            ParseOutcome::Inspect(_)
        ));
    }
}

#[test]
fn mft_style_flattened_globals_appear_once_and_short_paths_stay_stable() {
    #[derive(Facet)]
    struct MftGlobalArgs {
        /// Enable detailed diagnostics across all operations.
        #[facet(figue::named, default)]
        debug: bool,
        /// Select a diagnostic filter.
        #[facet(figue::named, default)]
        log_filter: Option<String>,
        /// Write diagnostic logs to a file.
        #[facet(figue::named, default)]
        log_file: Option<String>,
        /// Emit structured diagnostics alongside stderr output.
        #[facet(figue::named, default)]
        json: Option<String>,
        /// Stop after a named trace event.
        #[facet(figue::named, default)]
        stop_after: Option<String>,
        /// Stop after the given human-readable duration.
        #[facet(figue::named, default)]
        stop_after_duration: Option<String>,
    }
    #[derive(Facet)]
    struct MftCli {
        #[facet(flatten)]
        global_args: MftGlobalArgs,
        #[facet(flatten)]
        builtins: FigueBuiltins,
        #[facet(figue::subcommand)]
        command: MftCommand,
    }
    #[derive(Facet)]
    #[repr(u8)]
    #[allow(dead_code)]
    enum MftCommand {
        /// Scan indexed drives.
        Sync {
            #[facet(figue::named, default)]
            parallel: Option<usize>,
        },
        /// Search indexed paths.
        Query {
            #[facet(figue::positional)]
            needle: String,
        },
        /// Display current cache status.
        Status,
        /// Manage a local background service.
        Service(Service),
    }
    #[derive(Facet)]
    struct Service {
        #[facet(figue::subcommand)]
        operation: ServiceCommand,
    }
    #[derive(Facet)]
    #[repr(u8)]
    #[allow(dead_code)]
    enum ServiceCommand {
        /// Start the service.
        Start,
        /// Stop the service.
        Stop,
    }

    let config = |args: &[&str]| {
        builder::<MftCli>()
            .unwrap()
            .cli(|cli| cli.args(args.iter().copied()).strict())
            .help(|help| help.program_name("mft-fixture").version("0.7.1"))
            .build()
    };

    let commands = [
        vec!["sync"],
        vec!["query"],
        vec!["status"],
        vec!["service", "start"],
        vec!["service", "stop"],
    ];
    let verbose_total: usize = commands
        .iter()
        .map(|command| {
            let mut args = command.clone();
            args.push("--help");
            let figue::DriverError::Help { text, .. } = Driver::new(config(&args))
                .run()
                .into_result()
                .err()
                .unwrap()
            else {
                panic!("expected help");
            };
            text.len()
        })
        .sum();
    let figue::DriverError::Help { text, .. } = Driver::new(config(&["help", "list"]))
        .run()
        .into_result()
        .err()
        .unwrap()
    else {
        panic!("expected catalogue");
    };
    for flag in [
        "--[no-]debug",
        "--log-filter",
        "--log-file",
        "--json",
        "--stop-after-duration",
        "--[no-]help",
        "--[no-]version",
    ] {
        assert_eq!(
            text.matches(flag).count(),
            1,
            "missing/duplicate {flag}: {text}"
        );
    }
    assert!(text.contains("mft-fixture service stop") && text.contains("<NEEDLE>"));
    assert!(
        text.len() * 2 < verbose_total,
        "compact {} vs repeated {verbose_total}",
        text.len()
    );
    eprintln!(
        "MFT-shaped catalogue: {} bytes vs repeated {verbose_total}; reduction {:.1}%",
        text.len(),
        (1.0 - text.len() as f64 / verbose_total as f64) * 100.0
    );
    let figue::DriverError::Help { text, .. } = Driver::new(config(&["help", "list", "--short"]))
        .run()
        .into_result()
        .err()
        .unwrap()
    else {
        panic!("expected short catalogue");
    };
    assert_eq!(
        text.lines().collect::<Vec<_>>(),
        [
            "mft-fixture sync",
            "mft-fixture query",
            "mft-fixture status",
            "mft-fixture service start",
            "mft-fixture service stop",
        ]
    );
}

#[test]
fn help_alias_short_format_and_rich_command_layout() {
    #[derive(Facet)]
    struct AliasHost {
        #[facet(flatten)]
        builtins: FigueBuiltins,
        #[facet(
            figue::named,
            figue::alias = "output-format",
            figue::short = 'o',
            default
        )]
        render_as: Option<String>,
    }
    for prefix in [
        &["shape", "list"][..],
        &["shape", "show", "Sample"],
        &["--help"],
    ] {
        for flag in ["--render-as", "--output-format", "-o"] {
            let mut args = prefix.to_vec();
            args.extend([flag, "json-short"]);
            let mut config = builder::<AliasHost>()
                .unwrap()
                .cli(|c| c.args(args))
                .shape(|s| s.shapes([Sample::SHAPE]).resolver(|_| Some(Sample::SHAPE)))
                .build();
            formats().bind(&mut config.schema).unwrap();
            let ParseOutcome::Inspect(result) = Driver::new(config).run_inspected().unwrap() else {
                panic!("inspection expected")
            };
            assert_eq!(result.requested_format.as_deref(), Some("json-short"));
        }
    }
    let mut config = host(&[]);
    families().mount(&mut config.schema).unwrap();
    let help = figue::describe_cli_help(
        &config.schema,
        &["src".into(), "add".into(), "git".into()],
        &figue::HelpConfig::default(),
        CliHelpMode::Command,
        &["json"],
        None,
    )
    .unwrap();
    assert_eq!(help.target, ["source", "add", "git"]);
    assert!(
        figue::describe_cli_help(
            &config.schema,
            &["src".into(), "missing".into()],
            &figue::HelpConfig::default(),
            CliHelpMode::Command,
            &["json"],
            None
        )
        .is_err()
    );
    let rendered = inspect(&["echo", "--help", "-o", "text"])
        .render(&formats(), OutputContext::default())
        .unwrap();
    for expected in [
        "USAGE:",
        "OPTIONS:",
        "ARGUMENTS:",
        "--output-format <FORMAT>",
        "report-csv",
    ] {
        assert!(
            rendered.contains(expected),
            "missing {expected}: {rendered}"
        );
    }
    assert!(!rendered.contains("COMMANDS:"));
    let rendered = inspect(&["source", "--help"])
        .render(
            &formats(),
            OutputContext {
                is_terminal: true,
                color: false,
            },
        )
        .unwrap();
    assert!(rendered.contains("COMMANDS:"));
}

#[test]
fn streaming_writer_preserves_io_error_and_typed_payload() {
    use std::io::{self, Write};
    struct Broken;
    impl Write for Broken {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "closed downstream",
            ))
        }
        fn flush(&mut self) -> io::Result<()> {
            panic!("caller owns flush")
        }
    }
    let mut registry = formats();
    registry
        .register_writer(
            OutputFormatInfo {
                id: "stream".into(),
                description: "custom writer".into(),
                media_type: "text/plain".into(),
            },
            |_, _, writer| {
                writer.write_all(b"custom")?;
                Ok(())
            },
        )
        .unwrap();
    let sample = Sample {
        label: "Québec 🐯".into(),
        femtoseconds: i128::MAX,
    };
    for id in [
        "json",
        "json-short",
        "json-boxed",
        "json-boxed-short",
        "stream",
    ] {
        let mut actual = Vec::new();
        registry
            .write(&mut actual, id, &sample, OutputContext::default(), None)
            .unwrap();
        assert_eq!(
            actual,
            registry
                .render(id, &sample, OutputContext::default(), None)
                .unwrap()
                .as_bytes()
        );
        let error = registry
            .write(&mut Broken, id, &sample, OutputContext::default(), None)
            .unwrap_err();
        assert!(
            matches!(&error,figue::OutputFormatError::Io(e) if e.kind()==io::ErrorKind::BrokenPipe),
            "{id}: {error}"
        );
        assert!(std::error::Error::source(&error).is_some());
    }
    let inspection = inspect(&["--help", "-o", "json"]);
    let mut actual = Vec::new();
    inspection
        .write(&mut actual, &registry, OutputContext::default())
        .unwrap();
    assert_eq!(
        actual,
        inspection
            .render(&registry, OutputContext::default())
            .unwrap()
            .as_bytes()
    );
}

#[test]
fn styled_facets_redact_sensitive_fields_and_distinguish_syntax() {
    #[derive(Facet)]
    struct Private {
        label: String,
        #[facet(sensitive)]
        secret: String,
    }
    let sample = Private {
        label: "a  b".into(),
        secret: "do-not-disclose-sentinel".into(),
    };
    let registry = formats();
    for id in [
        "text",
        "ansi",
        "facet",
        "facet-short",
        "facet-boxed",
        "facet-boxed-short",
    ] {
        let output = registry
            .render(id, &sample, OutputContext::default(), None)
            .unwrap();
        assert!(!output.contains(&sample.secret), "{id}");
        assert!(output.contains("a  b"), "{id}");
    }
    let output = registry
        .render("ansi", &sample, OutputContext::default(), None)
        .unwrap();
    let codes = output
        .split('')
        .skip(1)
        .filter_map(|s| s.split_once('m').map(|(code, _)| code))
        .collect::<std::collections::HashSet<_>>();
    assert!(codes.len() > 2, "{output:?}");
}

#[test]
fn registry_validates_resolved_config_env_and_defaults() {
    #[derive(Facet, Debug)]
    struct Settings {
        #[facet(default = "invalid-default")]
        output_format: String,
    }
    #[derive(Facet, Debug)]
    struct Layered {
        #[facet(figue::config, figue::env_prefix = "FMT")]
        #[facet(flatten)]
        settings: Settings,
        #[facet(flatten)]
        builtins: FigueBuiltins,
    }
    for (file, env, args, expected) in [
        ("{}", None, &[][..], None),
        (
            r#"{"settings":{"output_format":"invalid-file"}}"#,
            None,
            &[][..],
            None,
        ),
        (
            r#"{"settings":{"output_format":"json"}}"#,
            Some("invalid-env"),
            &[][..],
            None,
        ),
        (
            r#"{"settings":{"output_format":"invalid-file"}}"#,
            Some("invalid-env"),
            &["--output-format", "json-short"][..],
            Some("json-short"),
        ),
        (
            r#"{"settings":{"output_format":"json"}}"#,
            None,
            &[][..],
            Some("json"),
        ),
        (
            r#"{"settings":{"output_format":"json"}}"#,
            None,
            &["--settings.output-format", "invalid-cli"][..],
            None,
        ),
    ] {
        let mut config = builder::<Layered>()
            .unwrap()
            .cli(|c| c.args(args.iter().copied()))
            .file(|f| f.content(file, "config.json"))
            .env(|e| {
                e.source(figue::MockEnv::from_pairs(
                    env.map(|v| ("FMT__OUTPUT_FORMAT", v)),
                ))
            })
            .build();
        formats().bind(&mut config.schema).unwrap();
        let result = Driver::new(config).run().into_result();
        if let Some(expected) = expected {
            assert_eq!(result.unwrap().value.settings.output_format, expected);
        } else {
            let error = result.unwrap_err().to_string();
            assert!(
                error.contains("unknown output format"),
                "{file}, {env:?}, {args:?}: {error}"
            );
        }
    }
}

#[test]
fn native_spans_preserve_path_terminators_and_literal_layout() {
    #[derive(Facet)]
    struct PathReceipt {
        root: String,
        label: String,
        next: String,
        count: i32,
        #[facet(sensitive)]
        secret: String,
    }
    let value = PathReceipt {
        root: r"C:\".into(),
        label: "literal  spaces\n  untouched \"quotes\"#".into(),
        next: r"D:\another\".into(),
        count: 7,
        secret: "hidden-secret".into(),
    };
    let registry = formats();
    let render = |id| {
        registry
            .render(id, &value, OutputContext::default(), None)
            .unwrap()
    };
    let plain = render("facet");
    let short = render("facet-short");
    assert!(short.contains(&value.label), "{short:?}");
    assert_eq!(short.matches('\n').count(), 1, "{short:?}");
    assert!(short.contains(r#"root: "C:\", label: "#), "{short:?}");
    assert!(
        short.contains(r#"next: "D:\another\", count: 7"#),
        "{short:?}"
    );
    let boxed = render("facet-boxed");
    assert!(boxed.contains("\n    root: "), "{boxed:?}");
    assert!(boxed.contains("\n    count: 7"), "{boxed:?}");
    assert!(boxed.contains(&value.label), "{boxed:?}");
    let boxed_short = render("facet-boxed-short");
    assert_eq!(boxed_short.matches('\n').count(), 1, "{boxed_short:?}");
    assert!(boxed_short.contains(&short), "{boxed_short:?}");
    let ansi = render("ansi");
    assert_eq!(strip_ansi_escapes::strip(&ansi), plain.as_bytes());
    assert!(ansi.contains('\u{1b}'));
    for output in [plain, short, boxed, boxed_short, ansi] {
        assert!(!output.contains(&value.secret));
    }
}

#[test]
fn ansi_after_drive_root_escapes_unsafe_data_without_losing_style() {
    #[derive(Facet)]
    struct PathReceipt {
        root: String,
        control: String,
        after: String,
        number: u8,
    }
    let value = PathReceipt {
        root: r"C:\".into(),
        control: "\u{1b}]52;c;literal\u{7}\u{1b}[39m\u{1b}[1m\u{1b}[38;2;1;0;3m".into(),
        after: "visible  spaces".into(),
        number: 42,
    };
    let registry = formats();
    let render = |id| {
        registry
            .render(id, &value, OutputContext::default(), None)
            .unwrap()
    };
    let text = render("text");
    let ansi = render("ansi");
    assert_eq!(strip_ansi_escapes::strip(&ansi), text.as_bytes());
    assert!(!ansi.contains("\u{1b}]52"), "{ansi:?}");
    assert!(!ansi.contains('\u{7}'), "{ansi:?}");
    assert!(text.contains("\\u{1b}"), "{text:?}");
    assert!(text.contains("visible  spaces"), "{text:?}");
    let after = ansi.find("visible  spaces").unwrap();
    assert!(
        ansi[after..].contains("\u{1b}["),
        "later spans unstyled: {ansi:?}"
    );
    assert!(ansi[after..].contains("42"), "{ansi:?}");
    assert!(!ansi.contains("\u{1b}[38;2;1;0;3m"), "{ansi:?}");
}

#[test]
fn native_spans_preserve_opaque_debug_literals() {
    #[derive(Facet)]
    #[facet(opaque)]
    struct Opaque(String);
    impl std::fmt::Debug for Opaque {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(f, "Opaque({:?})", self.0)
        }
    }
    #[derive(Facet)]
    struct Receipt {
        root: String,
        opaque: Opaque,
        next: String,
    }
    let value = Receipt {
        root: r"C:\".into(),
        opaque: Opaque("escaped \"quotes\"  with spaces and \\ endings".into()),
        next: "later".into(),
    };
    let registry = formats();
    let render = |id| {
        registry
            .render(id, &value, OutputContext::default(), None)
            .unwrap()
    };
    let opaque = format!("{:?}", value.opaque);
    let plain = render("facet");
    assert!(plain.contains(&opaque), "{plain:?}");
    let short = render("facet-short");
    assert!(!short.contains('\n'), "{short:?}");
    assert!(short.contains(&opaque), "{short:?}");
    let ansi = render("ansi");
    assert_eq!(strip_ansi_escapes::strip(&ansi), plain.as_bytes());
}

#[test]
fn exhausted_marker_palette_preserves_exact_plain_fallback() {
    #[derive(Facet)]
    struct Receipt {
        root: String,
        adversarial: String,
        next: String,
    }
    let value = Receipt {
        root: r"C:\".into(),
        adversarial: (0..=u8::MAX)
            .map(|seed| format!("\x1b[38;2;1;{seed};3m  "))
            .collect(),
        next: "later  spaces".into(),
    };
    let registry = formats();
    let render = |id| {
        registry
            .render(id, &value, OutputContext::default(), None)
            .unwrap()
    };
    // No private marker can be guaranteed absent. The complete plain value
    // is authoritative; the fallback neither guesses boundaries nor eats SGR data.
    assert_eq!(render("facet-short"), render("facet"));
    let text = render("text");
    assert_eq!(render("ansi"), text);
    assert!(!text.contains('\u{1b}'));
    assert!(text.contains(r"\u{1b}[38;2;1;255;3m  "));
}
