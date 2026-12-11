use facet::Facet;
use figue::{ConfigValue, Driver, DriverError, FigueBuiltins, builder, from_config_value};

#[derive(Debug, Facet)]
struct Host {
    #[facet(flatten)]
    builtins: FigueBuiltins,
    #[facet(figue::named, default)]
    verbose: bool,
    #[facet(figue::subcommand, default)]
    command: Option<HostCommand>,
}

#[repr(u8)]
#[derive(Debug, Facet)]
enum HostCommand {
    #[facet(figue::alias = "st")]
    Status,
}

#[derive(Debug, Facet)]
struct Inventory {
    #[facet(figue::named, default = 3)]
    limit: usize,
}

#[test]
fn mounted_command_uses_one_schema_for_parsing_help_and_completions() {
    let config = |args: &[&str]| {
        let mut config = builder::<Host>()
            .unwrap()
            .cli(|cli| cli.args(args.iter().copied()).strict())
            .help(|help| help.program_name("test"))
            .build();
        config
            .schema
            .mount_top_level("inventory", &["inv"], Inventory::SHAPE)
            .unwrap();
        config
    };
    let (host, inventory) = Driver::new(config(&["inv", "--verbose"]))
        .run_with(|value| {
            let ConfigValue::Object(root) = value else {
                panic!("expected a root object")
            };
            let mut host = root.clone();
            let Some(ConfigValue::Enum(selected)) = host.value.shift_remove("command") else {
                panic!("expected a selected command")
            };
            assert_eq!(selected.value.variant, "inventory");
            let mut args = root.clone();
            args.value = selected.value.fields;
            Ok((
                from_config_value::<Host>(&ConfigValue::Object(host))?,
                from_config_value::<Inventory>(&ConfigValue::Object(args))?,
            ))
        })
        .into_result()
        .unwrap()
        .get();
    assert!(host.verbose && host.command.is_none());
    assert_eq!(inventory.limit, 3);

    let Err(DriverError::Help { text, .. }) =
        Driver::new(config(&["inv", "--help"])).run().into_result()
    else {
        panic!("expected help for the mounted command")
    };
    assert!(text.contains("inventory") && text.contains("--limit") && text.contains("verbose"));

    let Err(DriverError::Completions { script }) = Driver::new(config(&["--completions", "bash"]))
        .run()
        .into_result()
    else {
        panic!("expected Bash completions")
    };
    assert!(script.contains("inventory") && script.contains("--limit"));
}

#[test]
fn rejected_mount_keeps_its_host_alias_available() {
    let mut config = builder::<Host>()
        .unwrap()
        .cli(|cli| cli.args(["st"]))
        .build();
    let error = config
        .schema
        .mount_top_level("inventory", &["st"], Inventory::SHAPE)
        .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("duplicate subcommand spelling `st`")
    );
    let host = Driver::new(config).run().into_result().unwrap().get();
    assert!(matches!(host.command, Some(HostCommand::Status)));
}
