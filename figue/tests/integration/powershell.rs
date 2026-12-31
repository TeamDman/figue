//! Drive a real native completer in a disposable, profile-free PowerShell process.

use std::io::ErrorKind;
use std::process::Command;

use facet::Facet;
use figue::{
    self as args, Driver, DriverError, FigueBuiltins, Shell, generate_completions_for_shape,
};

// These fixtures form one CLI, with global options and multiple command levels.
#[derive(Debug, Facet)]
struct Cli {
    #[facet(flatten)]
    builtins: FigueBuiltins,
    /// Don't run $(throw 'interpolated') or `anything`. A smart quote ’ is literal.
    #[facet(args::named, args::short = 'v', args::counted, default)]
    verbose: u8,
    #[facet(args::named, args::short = 'o', args::alias = "out")]
    output: Option<String>,
    #[facet(args::named, args::short = 'f', args::alias = "fmt")]
    format: Option<Format>,
    #[facet(args::named)]
    color: Option<Option<Format>>,
    #[facet(args::named)]
    location: Option<Location>,
    #[facet(args::config, flatten)]
    settings: Option<Settings>,
    #[facet(args::subcommand)]
    command: Option<Action>,
}

#[derive(Debug, Facet)]
#[repr(u8)]
enum Location {
    SavedGames,
    Local,
}

#[derive(Debug, Facet)]
struct Settings {
    #[facet(default)]
    enabled: bool,
    rendering: Option<Format>,
}

#[derive(Debug, Facet)]
struct Mounted {
    #[facet(args::named)]
    limit: Option<u16>,
}

#[derive(Debug, Facet)]
#[repr(u8)]
#[facet(rename_all = "kebab-case")]
enum Format {
    #[facet(alias = "plain text")]
    Text,
    JsonLines,
    #[facet(rename = "O'Reilly $(throw 1)")]
    Report,
}

#[derive(Debug, Facet)]
#[repr(u8)]
enum Action {
    /// Manage the user's repositories.
    #[facet(rename = "repo", args::alias = "repositories", args::short = 'r')]
    Repository {
        #[facet(args::subcommand)]
        command: Operation,
    },
    Status,
}

#[derive(Debug, Facet)]
#[repr(u8)]
enum Operation {
    #[facet(args::alias = "add")]
    Create {
        /// Replace the existing item.
        #[facet(args::named, args::short = 'f', args::alias = "replace")]
        force: bool,
        #[facet(args::positional)]
        name: String,
        #[facet(args::positional)]
        format: Format,
        #[facet(args::positional, default)]
        extra: Vec<Format>,
    },
}

fn script(arguments: &[&str], name: &str) -> String {
    let mut config = figue::builder::<Cli>()
        .unwrap()
        .cli(|cli| cli.args_os(arguments).strict())
        .help(|help| help.program_name(name))
        .shape(|shape| {
            shape.resolver(|_| None).shapes([
                figue::ShapeEntry::new(Format::SHAPE).with_name("User's $record [1]"),
                figue::ShapeEntry::new(Cli::SHAPE)
                    .with_name("Item")
                    .with_qualified_name("a::Item"),
                figue::ShapeEntry::new(Mounted::SHAPE)
                    .with_name("Item")
                    .with_qualified_name("b::Item"),
            ])
        })
        .build();
    config
        .schema
        .mount_top_level("inventory", &["inv"], Mounted::SHAPE)
        .unwrap();
    let error = Driver::new(config).run().unwrap_err();
    assert_eq!(error.exit_code(), 0, "{error}");
    let DriverError::Completions { script } = error else {
        panic!("expected completions, got {error}");
    };
    script
}

#[test]
fn powershell_spellings_reach_the_same_generator() {
    let expected = script(&["--completions", "powershell"], "figue-probe");
    assert_eq!(expected, script(&["--completions=pwsh"], "figue-probe.exe"));
    assert_eq!(
        expected,
        script(
            &["--completions", "PwSh"],
            r"C:\Program Files\figue-probe.EXE"
        )
    );
    assert!(expected.is_ascii());
    assert!(expected.contains("Register-ArgumentCompleter -Native"));
    assert!(!expected.contains("Invoke-Expression"));
    assert!(expected.contains("'--format', '--fmt', '-f'"));
    assert!(expected.contains("'repo', 'repositories', 'r'"));
    assert!(expected.contains("'text', 'json-lines', 'O''Reilly $(throw 1)', 'plain text'"));
    let direct = generate_completions_for_shape(Cli::SHAPE, Shell::PowerShell, "/bin/figue-probe");
    assert!(direct.contains("'figue-probe', 'figue-probe.exe'"));
    assert!(!direct.contains("--shape"));
    assert!(!direct.contains("'--depth'"));
}

#[test]
fn powershell_suggestions_are_accepted_by_the_cli() {
    let output = figue::from_slice::<Cli>(&[
        "--location",
        "SavedGames",
        "--rendering",
        "plain text",
        "--format=O'Reilly $(throw 1)",
        "repositories",
        "add",
        "-f",
        "name with spaces",
        "plain text",
        "json-lines",
    ])
    .into_result()
    .unwrap();
    assert!(matches!(output.value.location, Some(Location::SavedGames)));
    assert!(matches!(output.value.format, Some(Format::Report)));
    assert!(matches!(
        output.value.settings.unwrap().rendering,
        Some(Format::Text)
    ));
    let Action::Repository {
        command:
            Operation::Create {
                force,
                name,
                format,
                extra,
            },
    } = output.value.command.unwrap()
    else {
        panic!("alias did not select repo create");
    };
    assert!(force);
    assert_eq!(name, "name with spaces");
    assert!(matches!(format, Format::Text));
    assert!(matches!(extra.as_slice(), [Format::JsonLines]));
}

#[test]
fn powershell_native_completions() {
    let generated = script(&["--completions", "pwsh"], "figue-probe");
    let hostile = generate_completions_for_shape(
        FigueBuiltins::SHAPE,
        Shell::PowerShell,
        "O'Brien ’; throw 'executed'; # $(throw 'subexpression')\nthrow 'newline'",
    );
    let probe = format!(
        "$ErrorActionPreference = 'Stop'\n\
         $ProgressPreference = 'SilentlyContinue'\n\
         Set-StrictMode -Version Latest\n\
         Set-Alias -Name figue-alias -Value figue-probe.exe\n\
         Set-Alias -Name chain -Value figue-alias\n\
         $root = 'untouched'\n\
         {generated}\n{}",
        include_str!("powershell.ps1"),
    );

    // Keep each -Command below the Windows command-line limit.
    let hostile_probe = format!(
        "$ErrorActionPreference = 'Stop'\n{hostile}\nWrite-Output 'literal metadata checks passed'"
    );

    for shell in ["pwsh", "powershell"] {
        if shell == "powershell" && !cfg!(windows) {
            continue;
        }
        for (script, marker) in [
            (&probe, "completion checks passed"),
            (&hostile_probe, "literal metadata checks passed"),
        ] {
            let result = Command::new(shell)
                .args([
                    "-NoLogo",
                    "-NoProfile",
                    "-NonInteractive",
                    "-Command",
                    script,
                ])
                .output();
            let output = match result {
                Err(e) if shell == "pwsh" && e.kind() == ErrorKind::NotFound => {
                    eprintln!("Skipping pwsh completion probe: executable unavailable");
                    break;
                }
                other => other.unwrap(),
            };
            let stdout = String::from_utf8_lossy(&output.stdout);
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert!(
                output.status.success() && stdout.contains(marker),
                "{shell} failed: {}\n{stdout}\n{stderr}",
                output.status
            );
            eprintln!("{shell}: {stdout}");
        }
    }
}
