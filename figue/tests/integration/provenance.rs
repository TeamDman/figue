//! Read-only provenance reporting on `DriverOutput`.

use facet::Facet;
use figue::{self as args, ConfigValue, Driver, MockEnv, Provenance, builder};

#[derive(Facet, Debug)]
struct ProvenanceArgs {
    #[facet(args::named)]
    verbose: bool,

    #[facet(args::config, args::env_prefix = "APP")]
    config: ProvenanceConfig,
}

#[derive(Facet, Debug)]
struct ProvenanceConfig {
    #[facet(default = "localhost")]
    host: String,

    #[facet(default = 8080)]
    port: u16,

    #[facet(default)]
    enabled: bool,

    database: ProvenanceDatabase,

    #[facet(default)]
    tls: Option<ProvenanceTls>,

    #[facet(default)]
    optional_port: Option<u16>,
}

#[derive(Facet, Debug)]
struct ProvenanceDatabase {
    url: String,

    #[facet(default = 10)]
    max_connections: u32,
}

#[derive(Facet, Debug)]
struct ProvenanceTls {
    cert_path: String,
}

fn run_layered_args() -> figue::DriverOutput<ProvenanceArgs> {
    let config_json = r#"{
        "config": {
            "database": {
                "url": "postgres://file/db"
            },
            "tls": {
                "cert_path": "/tmp/cert.pem"
            }
        }
    }"#;

    let env = MockEnv::from_pairs([("APP__PORT", "4000")]);

    let config = builder::<ProvenanceArgs>()
        .unwrap()
        .cli(|cli| {
            cli.args([
                "--verbose",
                "--config.host",
                "cli-host",
                "--config.optional-port",
                "9000",
            ])
        })
        .env(|env_config| env_config.source(env))
        .file(|file| file.content(config_json, "config.json"))
        .build();

    Driver::new(config).run().into_result().unwrap()
}

#[test]
fn provenance_types_are_exported_from_the_crate_root() {
    let file = figue::ConfigFile::new("config.json", "{}");
    let provenance = figue::Provenance::file(std::sync::Arc::new(file), "port", 0, 4);

    assert!(provenance.is_file());
}

#[test]
fn merged_config_exposes_the_layered_value() {
    let output = run_layered_args();
    let path = vec!["config".to_string(), "host".to_string()];

    match output.merged_config().get_by_path(&path) {
        Some(ConfigValue::String(host)) => assert_eq!(host.value, "cli-host"),
        other => panic!("expected merged config host string, got {other:?}"),
    }
}

#[test]
fn field_provenance_reports_each_layer() {
    let output = run_layered_args();
    let provenance = output.field_provenance();

    assert!(
        matches!(provenance.get("verbose"), Some(Provenance::Cli { .. })),
        "CLI flag provenance: {provenance:?}"
    );
    assert!(
        matches!(provenance.get("config.host"), Some(Provenance::Cli { .. })),
        "CLI config override provenance: {provenance:?}"
    );
    assert!(
        matches!(provenance.get("config.port"), Some(Provenance::Env { .. })),
        "environment provenance: {provenance:?}"
    );
    assert!(
        matches!(
            provenance.get("config.database.url"),
            Some(Provenance::File { .. })
        ),
        "file provenance for nested struct: {provenance:?}"
    );
    assert!(
        matches!(
            provenance.get("config.database.max_connections"),
            Some(Provenance::Default)
        ),
        "default provenance for nested struct: {provenance:?}"
    );
    assert!(
        matches!(provenance.get("config.enabled"), Some(Provenance::Default)),
        "default provenance for bool: {provenance:?}"
    );
    assert!(
        matches!(
            provenance.get("config.tls.cert_path"),
            Some(Provenance::File { .. })
        ),
        "file provenance inside Option: {provenance:?}"
    );
    assert!(
        matches!(
            provenance.get("config.optional_port"),
            Some(Provenance::Cli { .. })
        ),
        "CLI provenance for a present Option: {provenance:?}"
    );
    assert!(
        !provenance.keys().any(|path| path.starts_with("config.tls.key_path")),
        "paths that were not provided should be absent: {provenance:?}"
    );
}
